//! The `.dgd` package: manifest, Canonical AST and optional parts.

use std::collections::{BTreeMap, BTreeSet};

use dgd_crypto::{Keyfile, MasterKey, OpenLimits, Passphrase, SealedKind};
use docugrid_ast::{
    AssetRef, AstError, Block, BlockContent, Document, DocumentEntry, DocumentId, DocumentList,
    Removed, SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::container::{ContainerKind, PLAIN_MAGIC};
use crate::names::{PartKind, classify};
use crate::zipio::{peek, read_entries, write_entries};
use crate::{SecureBuf, VaultError};

/// Package format version of a file with one document, in `document.json`.
/// Such a file is still written like this, so a DocuGrid from before Phase MD
/// opens it.
pub const PACKAGE_FORMAT_VERSION: u32 = 1;
/// Package format version of a file with a list of documents: `documents.json`
/// and `documents/<id>.json` for each on it, in place of `document.json`.
pub const LISTED_FORMAT_VERSION: u32 = 2;

/// Limits applied while opening a container. All of them are checked before
/// the data they guard is decompressed or allocated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VaultLimits {
    /// Largest file accepted at all.
    pub max_container: usize,
    /// Most entries in the package ZIP.
    pub max_entries: usize,
    /// Largest single entry, uncompressed.
    pub max_entry: usize,
    /// Largest total of all entries, uncompressed.
    pub max_total: usize,
    /// Highest uncompressed/compressed ratio for entries over 64 KiB.
    pub max_ratio: u64,
    /// Encryption-layer limits (Argon2 parameters, plaintext size).
    pub crypto: OpenLimits,
}

impl Default for VaultLimits {
    fn default() -> Self {
        Self {
            max_container: 1024 * 1024 * 1024 + 1024 * 1024,
            max_entries: 10_000,
            max_entry: 512 * 1024 * 1024,
            max_total: 1024 * 1024 * 1024,
            max_ratio: 200,
            crypto: OpenLimits::default(),
        }
    }
}

/// `manifest.json`. Unknown fields are refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Always `"dgd"`.
    pub format: String,
    /// Package layout version ([`PACKAGE_FORMAT_VERSION`] or
    /// [`LISTED_FORMAT_VERSION`]).
    pub format_version: u32,
    /// Canonical AST schema version of the documents.
    pub schema_version: u32,
    /// Version of the DocuGrid build that wrote the file.
    pub app_version: String,
    /// Whether the package was inside an encrypted container. Must match the
    /// container, so an encrypted package can't be passed off as plain or
    /// the reverse.
    pub encrypted: bool,
    /// Whether `snapshots/*.parquet` are present.
    pub snapshot_embedded: bool,
}

const MAX_MANIFEST: usize = 64 * 1024;
/// Largest font file kept in a package.
pub const MAX_FONT: usize = 40 * 1024 * 1024;

impl Manifest {
    fn check(&self, encrypted: bool, listed: bool, has_snapshots: bool) -> Result<(), VaultError> {
        let bad = |m: &str| Err(VaultError::Manifest(m.to_owned()));
        if self.format != "dgd" {
            return bad("format must be \"dgd\"");
        }
        if self.format_version > LISTED_FORMAT_VERSION {
            return Err(VaultError::Newer);
        }
        if self.format_version != format_version(listed) {
            return bad("package format version does not match the documents present");
        }
        if self.schema_version != SCHEMA_VERSION {
            return bad("unsupported document schema version");
        }
        if self.app_version.is_empty()
            || self.app_version.len() > 64
            || !self
                .app_version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
        {
            return bad("app_version is not a version string");
        }
        if self.encrypted != encrypted {
            return bad("encrypted flag does not match the container");
        }
        if self.snapshot_embedded != has_snapshots {
            return bad("snapshot_embedded does not match the snapshots present");
        }
        Ok(())
    }
}

fn format_version(listed: bool) -> u32 {
    if listed {
        LISTED_FORMAT_VERSION
    } else {
        PACKAGE_FORMAT_VERSION
    }
}

/// Whether the package says that a later DocuGrid made it.
fn is_newer(zip: &[u8]) -> bool {
    #[derive(Deserialize)]
    struct Says {
        format: String,
        format_version: u32,
    }
    peek(zip, "manifest.json", MAX_MANIFEST)
        .and_then(|json| serde_json::from_slice::<Says>(&json).ok())
        .is_some_and(|m| m.format == "dgd" && m.format_version > LISTED_FORMAT_VERSION)
}

/// How to protect a package when writing it.
#[derive(Clone, Copy)]
pub enum Protection<'a> {
    /// Unprotected: `DGRD` magic followed by the ZIP.
    None,
    /// Encrypted under this master key (`DGPQ` for documents, `DGRC` for
    /// recovery drafts).
    Encrypted(&'a MasterKey),
}

impl std::fmt::Debug for Protection<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::None => "Protection::None",
            Self::Encrypted(_) => "Protection::Encrypted(..)",
        })
    }
}

/// How to unlock an encrypted container.
#[derive(Clone, Copy)]
pub enum Credentials<'a> {
    /// No secret (only plain containers will open).
    None,
    /// Passphrase, plus keyfile if the document uses one. Runs Argon2id.
    Passphrase {
        passphrase: &'a Passphrase,
        keyfile: Option<&'a Keyfile>,
    },
    /// A master key already derived this session (no Argon2).
    Master(&'a MasterKey),
}

impl std::fmt::Debug for Credentials<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::None => "Credentials::None",
            Self::Passphrase { .. } => "Credentials::Passphrase(..)",
            Self::Master(_) => "Credentials::Master(..)",
        })
    }
}

/// What the caller is opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    /// A saved document (`DGRD` or `DGPQ`).
    Document,
    /// An auto-recovery draft (`DGRD` or `DGRC`).
    Recovery,
}

/// Result of [`open`].
#[derive(Debug)]
pub struct Opened {
    /// The package content.
    pub package: Package,
    /// Its manifest as read.
    pub manifest: Manifest,
    /// Container kind found.
    pub kind: ContainerKind,
    /// The master key, kept in locked memory so the document can be saved
    /// again without asking for the passphrase. `None` for plain files.
    pub master: Option<MasterKey>,
}

/// A file's package in memory: its documents, one of them open, plus optional
/// parts. Part bytes are kept in zeroizing buffers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    list: DocumentList,
    /// The document that `list` says is open.
    document: Document,
    /// The others on `list`.
    others: BTreeMap<DocumentId, Document>,
    parts: BTreeMap<String, (PartKind, Zeroizing<Vec<u8>>)>,
}

fn bad_part(name: &str, reason: &'static str) -> VaultError {
    VaultError::BadPart {
        name: name.to_owned(),
        reason,
    }
}

/// Checks that a part's bytes are what its name says.
fn check_content(name: &str, kind: PartKind, data: &[u8]) -> Result<(), VaultError> {
    match kind {
        PartKind::Manifest
        | PartKind::Document
        | PartKind::DocumentList
        | PartKind::ListedDocument
        | PartKind::Theme
        | PartKind::DataQueries
        | PartKind::Charts
        | PartKind::SettingRows
        | PartKind::AgentLog
        | PartKind::SqlHistory
        | PartKind::VersionList => {
            serde_json::from_slice::<serde::de::IgnoredAny>(data)
                .map_err(|_| bad_part(name, "not well-formed JSON"))?;
        }
        PartKind::Bibliography => {
            let text = std::str::from_utf8(data).map_err(|_| bad_part(name, "not UTF-8"))?;
            if text.contains('\0') {
                return Err(bad_part(name, "contains NUL characters"));
            }
        }
        PartKind::Model => {
            if !data.starts_with(b"PK\x03\x04") {
                return Err(bad_part(name, "not an .xlsx file"));
            }
        }
        PartKind::Version => {
            if !data.starts_with(b"PK\x03\x04") {
                return Err(bad_part(name, "not a version of the report"));
            }
        }
        PartKind::Snapshot => {
            if data.len() < 8 || !data.starts_with(b"PAR1") || !data.ends_with(b"PAR1") {
                return Err(bad_part(name, "not a Parquet file"));
            }
        }
        PartKind::Font => {
            let (stem, ext) = name
                .trim_start_matches("fonts/")
                .split_once('.')
                .ok_or_else(|| bad_part(name, "bad font name"))?;
            if blake3::hash(data).to_hex().as_str() != stem {
                return Err(bad_part(name, "content does not match its BLAKE3 name"));
            }
            if data.len() > MAX_FONT {
                return Err(bad_part(name, "font file is too large"));
            }
            let magic = data.get(..4).unwrap_or_default();
            if ext == "woff2" {
                // Bytes 16 to 19 say how large the font is unpacked; whoever
                // unpacks it stops at the same limit, whatever they say.
                let unpacked = data.get(16..20).map(|b| [b[0], b[1], b[2], b[3]]);
                let fits = unpacked.is_some_and(|b| u32::from_be_bytes(b) as usize <= MAX_FONT);
                if magic != b"wOF2" || !fits {
                    return Err(bad_part(name, "not a WOFF2 font"));
                }
            } else if !matches!(magic, [0, 1, 0, 0] | b"OTTO" | b"true" | b"ttcf") {
                return Err(bad_part(name, "not a TrueType or OpenType font"));
            }
        }
        PartKind::Asset => {
            let (stem, ext) = name
                .trim_start_matches("assets/")
                .split_once('.')
                .ok_or_else(|| bad_part(name, "bad asset name"))?;
            if blake3::hash(data).to_hex().as_str() != stem {
                return Err(bad_part(name, "content does not match its BLAKE3 name"));
            }
            let ok = match ext {
                "png" => data.starts_with(b"\x89PNG\r\n\x1a\n"),
                "jpg" => data.starts_with(&[0xFF, 0xD8, 0xFF]),
                // SVG is sanitised before rendering (Phase 4); here it must at
                // least be UTF-8 text with an <svg> element.
                "svg" => std::str::from_utf8(data).is_ok_and(|s| s.contains("<svg")),
                _ => false,
            };
            if !ok {
                return Err(bad_part(name, "content does not match its file type"));
            }
        }
    }
    Ok(())
}

fn image_assets(blocks: &[Block], out: &mut Vec<AssetRef>) {
    for b in blocks {
        if let BlockContent::Image { asset, .. } = &b.content {
            out.push(asset.clone());
        }
    }
}

/// Documents taken out of a package, to put back or to forget.
#[derive(Debug, Clone)]
pub struct TakenDocuments {
    place: Removed,
    pub documents: BTreeMap<DocumentId, Document>,
}

impl Package {
    /// A package holding just a document.
    #[must_use]
    pub fn new(document: Document) -> Self {
        Self {
            list: DocumentList::single(),
            document,
            others: BTreeMap::new(),
            parts: BTreeMap::new(),
        }
    }

    /// The Canonical AST of the open document.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The open document's Canonical AST, mutably (edits should go through
    /// [`docugrid_ast::History`]).
    pub fn document_mut(&mut self) -> &mut Document {
        &mut self.document
    }

    /// The file's documents and their groups.
    #[must_use]
    pub fn list(&self) -> &DocumentList {
        &self.list
    }

    /// The id of the open document.
    #[must_use]
    pub fn open_id(&self) -> &DocumentId {
        &self.list.open
    }

    /// One of the documents, open or not.
    #[must_use]
    pub fn document_of(&self, id: &DocumentId) -> Option<&Document> {
        if *id == self.list.open {
            Some(&self.document)
        } else {
            self.others.get(id)
        }
    }

    /// Every document: the open one first.
    pub fn documents(&self) -> impl Iterator<Item = (&DocumentId, &Document)> {
        std::iter::once((&self.list.open, &self.document)).chain(&self.others)
    }

    /// Every document, mutably: the open one first.
    pub fn documents_mut(&mut self) -> impl Iterator<Item = (&DocumentId, &mut Document)> {
        std::iter::once((&self.list.open, &mut self.document)).chain(&mut self.others)
    }

    /// Makes `id` the open document. False if there is no such document.
    pub fn switch_to(&mut self, id: &DocumentId) -> bool {
        if *id == self.list.open {
            return true;
        }
        let Some(next) = self.others.remove(id) else {
            return false;
        };
        let before = std::mem::replace(&mut self.document, next);
        let left = std::mem::replace(&mut self.list.open, id.clone());
        self.others.insert(left, before);
        true
    }

    /// Adds a document to a group ([`DocumentList::add`]) and answers its id.
    /// The open document stays the open one.
    ///
    /// # Errors
    /// [`VaultError`] if the document, its name or the group's is not valid,
    /// or the file holds as many as it can.
    pub fn add_document(
        &mut self,
        document: Document,
        name: Option<String>,
        group: Option<&str>,
    ) -> Result<DocumentId, VaultError> {
        document.validate()?;
        let id = DocumentId::generate()?;
        let entry = DocumentEntry {
            id: id.clone(),
            name,
        };
        self.list.add(entry, group)?;
        self.others.insert(id.clone(), document);
        Ok(id)
    }

    /// Changes the names, the groups and the order of the documents; not
    /// which there are, nor which is open.
    ///
    /// # Errors
    /// [`VaultError`] if `change` fails or does more than that; the list is
    /// then as it was.
    pub fn arrange(
        &mut self,
        change: impl FnOnce(&mut DocumentList) -> Result<(), AstError>,
    ) -> Result<(), VaultError> {
        let mut next = self.list.clone();
        change(&mut next)?;
        next.validate()?;
        let ids = |list: &DocumentList| -> BTreeSet<DocumentId> {
            list.entries().map(|e| e.id.clone()).collect()
        };
        if next.open != self.list.open || ids(&next) != ids(&self.list) {
            return Err(bad_part(LIST, "documents were added or lost"));
        }
        self.list = next;
        Ok(())
    }

    /// Takes a document out of the package; not the open one.
    ///
    /// # Errors
    /// [`VaultError`] if it is the open one or there is no such document.
    pub fn take_document(&mut self, id: &DocumentId) -> Result<TakenDocuments, VaultError> {
        let place = self.list.remove(id)?;
        Ok(self.taken(place))
    }

    /// Takes a group and its documents out of the package.
    ///
    /// # Errors
    /// [`VaultError`] if the open document is in it or there is no such
    /// group.
    pub fn take_group(&mut self, name: &str) -> Result<TakenDocuments, VaultError> {
        let place = self.list.remove_group(name)?;
        Ok(self.taken(place))
    }

    /// The documents that the list doesn't have any more.
    fn taken(&mut self, place: Removed) -> TakenDocuments {
        let list = &self.list;
        let (kept, documents) = std::mem::take(&mut self.others)
            .into_iter()
            .partition(|(id, _)| list.entry(id).is_some());
        self.others = kept;
        TakenDocuments { place, documents }
    }

    /// Puts back what was taken out, where it was.
    ///
    /// # Errors
    /// [`VaultError`] when the file has too many documents for it by now.
    pub fn put_back(&mut self, taken: &TakenDocuments) -> Result<(), VaultError> {
        self.list.put_back(taken.place.clone())?;
        self.others.extend(taken.documents.clone());
        Ok(())
    }

    /// Adds an image and returns its content-addressed reference.
    ///
    /// # Errors
    /// [`VaultError::BadPart`] if `ext` is not `png`, `jpg` or `svg` or the
    /// bytes are not that type.
    pub fn add_asset(&mut self, ext: &str, bytes: Vec<u8>) -> Result<AssetRef, VaultError> {
        let name = format!("assets/{}.{ext}", blake3::hash(&bytes).to_hex());
        self.set_part(&name, bytes)?;
        AssetRef::new(name.trim_start_matches("assets/")).map_err(VaultError::Ast)
    }

    /// Adds or replaces an optional part (`theme.json`, `model.xlsx`,
    /// `data_queries.json`, `bibliography.bib`, `assets/...`,
    /// `snapshots/...`, `fonts/...`).
    ///
    /// # Errors
    /// [`VaultError::UnsafeEntry`] for a name off the allow-list (or
    /// `manifest.json` or a document, which the package writes itself);
    /// [`VaultError::BadPart`] if the bytes don't match the name.
    pub fn set_part(&mut self, name: &str, bytes: Vec<u8>) -> Result<(), VaultError> {
        let bytes = Zeroizing::new(bytes);
        let kind = classify(name)
            .filter(|k| {
                !matches!(
                    k,
                    PartKind::Manifest
                        | PartKind::Document
                        | PartKind::DocumentList
                        | PartKind::ListedDocument
                )
            })
            .ok_or_else(|| VaultError::unsafe_entry(name.as_bytes(), "not an optional part"))?;
        check_content(name, kind, &bytes)?;
        self.parts.insert(name.to_owned(), (kind, bytes));
        Ok(())
    }

    /// An optional part's bytes.
    #[must_use]
    pub fn part(&self, name: &str) -> Option<&[u8]> {
        self.parts.get(name).map(|(_, d)| d.as_slice())
    }

    /// Removes an optional part.
    pub fn remove_part(&mut self, name: &str) -> bool {
        self.parts.remove(name).is_some()
    }

    /// Names of the optional parts, sorted.
    pub fn part_names(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }

    fn has_snapshots(&self) -> bool {
        self.parts.values().any(|(k, _)| *k == PartKind::Snapshot)
    }

    /// Image assets referenced by the documents that the package lacks.
    #[must_use]
    pub fn missing_assets(&self) -> Vec<AssetRef> {
        let mut refs = Vec::new();
        for s in self.documents().flat_map(|(_, d)| &d.sections) {
            image_assets(&s.blocks, &mut refs);
        }
        refs.retain(|r| !self.parts.contains_key(&format!("assets/{}", r.as_str())));
        refs
    }

    /// The first picture a document shows must be here, and so all.
    fn check_assets(&self) -> Result<(), VaultError> {
        match self.missing_assets().first() {
            Some(missing) => Err(bad_part(
                missing.as_str(),
                "image asset is missing from the package",
            )),
            None => Ok(()),
        }
    }

    fn zip(&self, encrypted: bool) -> Result<SecureBuf, VaultError> {
        self.check_assets()?;
        let list = (!self.list.is_single()).then_some(&self.list);
        self.zip_parts(encrypted, &self.document, list, |_| true)
    }

    /// What of a package a version of a document has of its own. Pictures
    /// and fonts stay beside it in the package, shared by all versions;
    /// versions have no versions; what agents did and which SQL was run is
    /// told once.
    fn in_version(kind: PartKind) -> bool {
        !matches!(
            kind,
            PartKind::DocumentList
                | PartKind::ListedDocument
                | PartKind::Asset
                | PartKind::Font
                | PartKind::Version
                | PartKind::VersionList
                | PartKind::AgentLog
                | PartKind::SettingRows
                | PartKind::SqlHistory
        )
    }

    /// The document `id` as it is now, with the file's data, to keep as a
    /// part named `versions/<time>.zip`: a package of one document.
    ///
    /// # Errors
    /// [`VaultError`] if there is no such document or it is invalid.
    pub fn to_version(&self, id: &DocumentId) -> Result<Vec<u8>, VaultError> {
        let document = self
            .document_of(id)
            .ok_or(VaultError::Missing("the document to keep a version of"))?;
        let zip = self.zip_parts(false, document, None, Self::in_version)?;
        Ok(zip.as_slice().to_vec())
    }

    /// The package that the part `version` holds, with the parts named in
    /// `shared` from this one.
    ///
    /// # Errors
    /// [`VaultError`] if there is no such version, it is damaged, holds
    /// something a version hasn't, or a picture of it is missing.
    pub fn from_version(
        &self,
        version: &str,
        shared: impl IntoIterator<Item = impl AsRef<str>>,
        limits: &VaultLimits,
    ) -> Result<Self, VaultError> {
        let Some((PartKind::Version, zip)) = self.parts.get(version).map(|(k, d)| (*k, d)) else {
            return Err(bad_part(version, "no such version in the package"));
        };
        let (mut package, _) = read_zip(zip, false, limits)?;
        if !package.list.is_single() {
            return Err(bad_part(version, "a version holds one document"));
        }
        if let Some((name, _)) = package
            .parts
            .iter()
            .find(|(_, (k, _))| !Self::in_version(*k))
        {
            return Err(bad_part(name, "not allowed in a version of the report"));
        }
        for name in shared {
            let name = name.as_ref();
            if let Some(part) = self.parts.get(name)
                && matches!(part.0, PartKind::Asset | PartKind::Font)
            {
                package.parts.insert(name.to_owned(), part.clone());
            }
        }
        package.check_assets()?;
        Ok(package)
    }

    /// With `list`, all its documents are written, else `document` alone.
    fn zip_parts(
        &self,
        encrypted: bool,
        document: &Document,
        list: Option<&DocumentList>,
        wanted: impl Fn(PartKind) -> bool,
    ) -> Result<SecureBuf, VaultError> {
        // The names and JSON of the documents; the list goes before them.
        let mut documents = Vec::new();
        if let Some(list) = list {
            list.validate()?;
            documents.push(json_entry(LIST.to_owned(), PartKind::DocumentList, list)?);
            for (id, document) in self.documents() {
                document.validate()?;
                let name = listed_name(id);
                documents.push(json_entry(name, PartKind::ListedDocument, document)?);
            }
        } else {
            document.validate()?;
            let name = "document.json".to_owned();
            documents.push(json_entry(name, PartKind::Document, document)?);
        }
        let manifest = Manifest {
            format: "dgd".to_owned(),
            format_version: format_version(list.is_some()),
            schema_version: SCHEMA_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            encrypted,
            snapshot_embedded: self.has_snapshots(),
        };
        let manifest = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| VaultError::Manifest(e.to_string()))?;
        let mut ordered: Vec<(&str, PartKind, &[u8])> = self
            .parts
            .iter()
            .filter(|(_, (k, _))| wanted(*k))
            .map(|(n, (k, d))| (n.as_str(), *k, d.as_slice()))
            .collect();
        ordered.sort_by(|a, b| (a.1, a.0).cmp(&(b.1, b.0)));
        let hint = manifest.len()
            + documents.iter().map(|(_, _, d)| d.len()).sum::<usize>()
            + ordered.iter().map(|(_, _, d)| d.len()).sum::<usize>()
            + 128 * (ordered.len() + documents.len() + 1);
        let documents = documents
            .iter()
            .map(|(n, k, d)| (n.as_str(), *k, d.as_slice()));
        let entries = std::iter::once(("manifest.json", PartKind::Manifest, manifest.as_slice()))
            .chain(documents)
            .chain(ordered);
        write_entries(entries, hint)
    }

    /// Serialises the package as a saved document: `DGRD` + ZIP when
    /// unprotected, `DGPQ` ciphertext when encrypted. For an encrypted
    /// document, the plaintext ZIP exists only in a zeroizing buffer and is
    /// wiped before this returns.
    ///
    /// # Errors
    /// [`VaultError`] if the document is invalid, an image asset is missing
    /// or encryption fails.
    pub fn to_bytes(&self, protection: Protection<'_>) -> Result<Vec<u8>, VaultError> {
        self.serialise(protection, SealedKind::Document)
    }

    /// Serialises the package as an auto-recovery draft: `DGRC` when
    /// encrypted (keys derived from `K_tmp`, so a draft can never be opened
    /// as a document or the reverse), plain `DGRD` otherwise.
    ///
    /// # Errors
    /// As [`Package::to_bytes`].
    pub fn to_recovery_bytes(&self, protection: Protection<'_>) -> Result<Vec<u8>, VaultError> {
        self.serialise(protection, SealedKind::Recovery)
    }

    fn serialise(
        &self,
        protection: Protection<'_>,
        kind: SealedKind,
    ) -> Result<Vec<u8>, VaultError> {
        match protection {
            Protection::None => {
                let zip = self.zip(false)?;
                let mut out = Vec::with_capacity(PLAIN_MAGIC.len() + zip.len());
                out.extend_from_slice(&PLAIN_MAGIC);
                out.extend_from_slice(zip.as_slice());
                Ok(out)
            }
            Protection::Encrypted(master) => {
                let zip = self.zip(true)?;
                Ok(dgd_crypto::seal(kind, master, zip.as_slice())?)
            }
        }
    }
}

const LIST: &str = "documents.json";

fn listed_name(id: &DocumentId) -> String {
    format!("documents/{id}.json")
}

/// An entry to write, serialised straight into a zeroizing buffer so that no
/// growing Vec leaves copies of the document text behind.
fn json_entry(
    name: String,
    kind: PartKind,
    value: &impl Serialize,
) -> Result<(String, PartKind, SecureBuf), VaultError> {
    let mut json = SecureBuf::with_capacity(64 * 1024);
    serde_json::to_writer(&mut json, value)
        .map_err(|e| VaultError::Ast(docugrid_ast::AstError::Schema(e.to_string())))?;
    Ok((name, kind, json))
}

fn from_zip(
    zip: &[u8],
    encrypted: bool,
    limits: &VaultLimits,
) -> Result<(Package, Manifest), VaultError> {
    let read = read_zip(zip, encrypted, limits)?;
    read.0.check_assets()?;
    Ok(read)
}

/// A package as its ZIP has it. The caller checks its pictures.
fn read_zip(
    zip: &[u8],
    encrypted: bool,
    limits: &VaultLimits,
) -> Result<(Package, Manifest), VaultError> {
    let mut manifest = None;
    let mut single = None;
    let mut list = None;
    let mut listed = BTreeMap::new();
    let mut parts = BTreeMap::new();
    let entries = read_entries(zip, limits).map_err(|e| {
        // A later layout can have entries that this one doesn't know.
        if is_newer(zip) { VaultError::Newer } else { e }
    })?;
    for e in entries {
        check_content(&e.name, e.kind, &e.data)?;
        match e.kind {
            PartKind::Manifest => {
                if e.data.len() > MAX_MANIFEST {
                    return Err(VaultError::Limit("manifest.json too large"));
                }
                let m: Manifest = serde_json::from_slice(&e.data)
                    .map_err(|err| VaultError::Manifest(err.to_string()))?;
                manifest = Some(m);
            }
            PartKind::Document => single = Some(Document::from_json(&e.data)?),
            PartKind::DocumentList => {
                let read = DocumentList::from_json(&e.data);
                list = Some(read.map_err(|error| VaultError::Listed {
                    name: e.name,
                    error,
                })?);
            }
            PartKind::ListedDocument => {
                let document =
                    Document::from_json(&e.data).map_err(|error| VaultError::Listed {
                        name: e.name.clone(),
                        error,
                    })?;
                listed.insert(e.name, document);
            }
            kind => {
                parts.insert(e.name, (kind, e.data));
            }
        }
    }
    let manifest = manifest.ok_or(VaultError::Missing("manifest.json"))?;
    let has_list = list.is_some();
    let (list, document, others) = match (list, single) {
        (Some(list), None) => {
            let (document, others) = take_listed(&list, &mut listed)?;
            (list, document, others)
        }
        (Some(_), Some(_)) => {
            return Err(bad_part(
                "document.json",
                "not allowed beside a list of documents",
            ));
        }
        (None, Some(document)) => (DocumentList::single(), document, BTreeMap::new()),
        (None, None) => return Err(VaultError::Missing("document.json")),
    };
    // One that nothing shows would travel with the file unseen.
    if let Some(name) = listed.keys().next() {
        return Err(bad_part(name, "not on the file's list of documents"));
    }
    let package = Package {
        list,
        document,
        others,
        parts,
    };
    manifest.check(encrypted, has_list, package.has_snapshots())?;
    Ok((package, manifest))
}

/// The open document on `list` and the others, taken out of those read.
fn take_listed(
    list: &DocumentList,
    read: &mut BTreeMap<String, Document>,
) -> Result<(Document, BTreeMap<DocumentId, Document>), VaultError> {
    let mut others = BTreeMap::new();
    for entry in list.entries() {
        let name = listed_name(&entry.id);
        let document = read
            .remove(&name)
            .ok_or_else(|| bad_part(&name, "on the list of documents but missing"))?;
        others.insert(entry.id.clone(), document);
    }
    let open = others
        .remove(&list.open)
        .ok_or(VaultError::Missing("the open document"))?;
    Ok((open, others))
}

/// Opens a container.
///
/// The magic header is checked first and the file size second; nothing else
/// is parsed for an unknown or oversized file. Encrypted containers are
/// authenticated chunk by chunk before the ZIP inside is looked at.
///
/// # Errors
/// [`VaultError`] describing the first problem found.
pub fn open(
    bytes: &[u8],
    expect: Expect,
    credentials: Credentials<'_>,
    limits: &VaultLimits,
) -> Result<Opened, VaultError> {
    let kind = ContainerKind::detect(bytes)?;
    let allowed = match expect {
        Expect::Document => matches!(kind, ContainerKind::Plain | ContainerKind::Encrypted),
        Expect::Recovery => matches!(
            kind,
            ContainerKind::Plain | ContainerKind::EncryptedRecovery
        ),
    };
    if !allowed {
        return Err(VaultError::WrongKind {
            expected: match expect {
                Expect::Document => "a document",
                Expect::Recovery => "an auto-recovery draft",
            },
            found: kind.describe(),
        });
    }
    if bytes.len() > limits.max_container {
        return Err(VaultError::Limit("file larger than allowed"));
    }
    if kind == ContainerKind::Plain {
        let (package, manifest) = from_zip(&bytes[PLAIN_MAGIC.len()..], false, limits)?;
        return Ok(Opened {
            package,
            manifest,
            kind,
            master: None,
        });
    }
    let (master, plain) = match credentials {
        Credentials::None => {
            return Err(VaultError::Crypto(dgd_crypto::CryptoError::BadPassphrase));
        }
        Credentials::Passphrase {
            passphrase,
            keyfile,
        } => {
            let (_, master, plain) = dgd_crypto::open(bytes, passphrase, keyfile, &limits.crypto)?;
            (master, plain)
        }
        Credentials::Master(m) => {
            let (_, plain) = dgd_crypto::open_with_master(bytes, m, &limits.crypto)?;
            (m.duplicate(), plain)
        }
    };
    let (package, manifest) = from_zip(&plain, true, limits)?;
    Ok(Opened {
        package,
        manifest,
        kind,
        master: Some(master),
    })
}
