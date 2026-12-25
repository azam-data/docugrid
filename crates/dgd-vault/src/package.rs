//! The `.dgd` package: manifest, Canonical AST and optional parts.

use std::collections::BTreeMap;

use dgd_crypto::{Keyfile, MasterKey, OpenLimits, Passphrase, SealedKind};
use docugrid_ast::{AssetRef, Block, BlockContent, Document, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::container::{ContainerKind, PLAIN_MAGIC};
use crate::names::{PartKind, classify};
use crate::zipio::{read_entries, write_entries};
use crate::{SecureBuf, VaultError};

/// Package format version written in `manifest.json`.
pub const PACKAGE_FORMAT_VERSION: u32 = 1;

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
    /// Package layout version ([`PACKAGE_FORMAT_VERSION`]).
    pub format_version: u32,
    /// Canonical AST schema version of `document.json`.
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
    fn check(&self, encrypted: bool, has_snapshots: bool) -> Result<(), VaultError> {
        let bad = |m: &str| Err(VaultError::Manifest(m.to_owned()));
        if self.format != "dgd" {
            return bad("format must be \"dgd\"");
        }
        if self.format_version != PACKAGE_FORMAT_VERSION {
            return bad("unsupported package format version");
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

/// A document package in memory: the AST plus optional parts. Part bytes
/// are kept in zeroizing buffers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    document: Document,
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
        | PartKind::Theme
        | PartKind::DataQueries
        | PartKind::Charts
        | PartKind::AgentLog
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
            let stem = name
                .trim_start_matches("fonts/")
                .split_once('.')
                .map(|(stem, _)| stem)
                .ok_or_else(|| bad_part(name, "bad font name"))?;
            if blake3::hash(data).to_hex().as_str() != stem {
                return Err(bad_part(name, "content does not match its BLAKE3 name"));
            }
            if data.len() > MAX_FONT {
                return Err(bad_part(name, "font file is too large"));
            }
            let magic = data.get(..4).unwrap_or_default();
            if !matches!(magic, [0, 1, 0, 0] | b"OTTO" | b"true" | b"ttcf") {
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

impl Package {
    /// A package holding just a document.
    #[must_use]
    pub fn new(document: Document) -> Self {
        Self {
            document,
            parts: BTreeMap::new(),
        }
    }

    /// The Canonical AST.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The Canonical AST, mutably (edits should go through
    /// [`docugrid_ast::History`]).
    pub fn document_mut(&mut self) -> &mut Document {
        &mut self.document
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
    /// `manifest.json` / `document.json`, which the package writes itself);
    /// [`VaultError::BadPart`] if the bytes don't match the name.
    pub fn set_part(&mut self, name: &str, bytes: Vec<u8>) -> Result<(), VaultError> {
        let bytes = Zeroizing::new(bytes);
        let kind = classify(name)
            .filter(|k| !matches!(k, PartKind::Manifest | PartKind::Document))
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

    /// Image assets referenced by the document that the package lacks.
    #[must_use]
    pub fn missing_assets(&self) -> Vec<AssetRef> {
        let mut refs = Vec::new();
        for s in &self.document.sections {
            image_assets(&s.blocks, &mut refs);
        }
        refs.retain(|r| !self.parts.contains_key(&format!("assets/{}", r.as_str())));
        refs
    }

    /// The first picture the document shows must be here, and so all.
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
        self.zip_parts(encrypted, |_| true)
    }

    /// What of a package a version of the report has of its own. Pictures
    /// and fonts stay beside it in the package, shared by all versions;
    /// versions have no versions; what agents did is told once.
    fn in_version(kind: PartKind) -> bool {
        !matches!(
            kind,
            PartKind::Asset
                | PartKind::Font
                | PartKind::Version
                | PartKind::VersionList
                | PartKind::AgentLog
        )
    }

    /// The report as it is now, to keep as a part named
    /// `versions/<time>.zip`.
    ///
    /// # Errors
    /// [`VaultError`] if the document is invalid.
    pub fn to_version(&self) -> Result<Vec<u8>, VaultError> {
        Ok(self.zip_parts(false, Self::in_version)?.as_slice().to_vec())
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

    fn zip_parts(
        &self,
        encrypted: bool,
        wanted: impl Fn(PartKind) -> bool,
    ) -> Result<SecureBuf, VaultError> {
        self.document.validate()?;
        let manifest = Manifest {
            format: "dgd".to_owned(),
            format_version: PACKAGE_FORMAT_VERSION,
            schema_version: SCHEMA_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            encrypted,
            snapshot_embedded: self.has_snapshots(),
        };
        let manifest = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| VaultError::Manifest(e.to_string()))?;
        // Serialise straight into a zeroizing buffer so no growing Vec
        // leaves copies of the document text behind.
        let mut doc = SecureBuf::with_capacity(64 * 1024);
        serde_json::to_writer(&mut doc, &self.document)
            .map_err(|e| VaultError::Ast(docugrid_ast::AstError::Schema(e.to_string())))?;

        let mut ordered: Vec<(&str, PartKind, &[u8])> = self
            .parts
            .iter()
            .filter(|(_, (k, _))| wanted(*k))
            .map(|(n, (k, d))| (n.as_str(), *k, d.as_slice()))
            .collect();
        ordered.sort_by(|a, b| (a.1, a.0).cmp(&(b.1, b.0)));
        let hint = manifest.len()
            + doc.len()
            + ordered.iter().map(|(_, _, d)| d.len()).sum::<usize>()
            + 128 * (ordered.len() + 2);
        let entries = [
            ("manifest.json", PartKind::Manifest, manifest.as_slice()),
            ("document.json", PartKind::Document, doc.as_slice()),
        ]
        .into_iter()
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
    let mut document = None;
    let mut parts = BTreeMap::new();
    for e in read_entries(zip, limits)? {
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
            PartKind::Document => document = Some(Document::from_json(&e.data)?),
            kind => {
                parts.insert(e.name, (kind, e.data));
            }
        }
    }
    let manifest = manifest.ok_or(VaultError::Missing("manifest.json"))?;
    let document = document.ok_or(VaultError::Missing("document.json"))?;
    let package = Package { document, parts };
    manifest.check(encrypted, package.has_snapshots())?;
    Ok((package, manifest))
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
