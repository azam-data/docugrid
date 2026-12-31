//! Merging the signed ink back into the exported PDF, and checking it later.
//!
//! The merge is an **incremental update**: the exported PDF's bytes are kept
//! exactly as they were, and the new objects are appended after them. That
//! lets anyone check later that the original export is still intact by
//! hashing the first `OriginalLength` bytes of the signed file.
//!
//! Each signed page gets:
//! - the ink as an image with a soft mask (transparency), drawn with the
//!   Multiply blend mode so printed text under it stays readable;
//! - inside an optional content group named "Signed Validation Overlay",
//!   listed in every layer configuration and marked **locked**, so PDF
//!   viewers that honour locking (Acrobat does) do not let readers hide it;
//! - as `/Artifact` content, so screen readers skip it.
//!
//! The XMP metadata gets a `dgsb` record: the original's SHA-256 and length,
//! and per page the scan's SHA-256, the ink's SHA-256, the match score and
//! the number of findings. The schema is declared as a PDF/A extension
//! schema so the file stays PDF/A-2.
//!
//! **Rounds.** A signed PDF can be printed, signed and merged again. Each
//! round is one more incremental update with a layer of its own, and its
//! record takes the place of the one before, with the SHA-256 and length of
//! the file as it was before that round. That file is still there, at the
//! start of the new one, with its own record; [`verify`] follows them back
//! to the export.
//!
//! **Limit:** this record is a fingerprint, not a seal. Anyone with the file
//! can rebuild it and write a new record. A PAdES digital signature is the
//! real protection against forgery.

use lopdf::{Dictionary, Document, IncrementalDocument, Object, ObjectId, Stream, StringFormat};
use serde::{Deserialize, Serialize};

use crate::reference::PT_PER_MM;
use crate::{Check, Ink, LinedUpBy, SignbackError, sha256_hex};

/// Name of the layer that holds the signed ink of the first round.
pub const OVERLAY_LAYER: &str = "Signed Validation Overlay";
/// Most sign-back rounds one PDF can have.
pub const MAX_ROUNDS: usize = 20;
/// XMP namespace of the sign-back record.
pub const NAMESPACE: &str = "https://github.com/azam-data/docugrid/ns/signback/1.0/";
const TOOL: &str = concat!("DocuGrid sign-back ", env!("CARGO_PKG_VERSION"));

/// One page's ink to merge.
#[derive(Debug, Clone)]
pub struct SignedPage {
    /// Page, 0-based.
    pub page: usize,
    pub ink: Ink,
    pub scan_sha256: String,
    pub match_score: f64,
    pub findings: usize,
    /// Brush strokes the reviewer used to clear specks from the ink.
    pub ink_edits: usize,
    pub lined_up_by: LinedUpBy,
}

impl SignedPage {
    /// The ink of a [`Check`], or `None` when no ink was found.
    pub fn from_check(c: &Check) -> Option<Self> {
        Some(Self {
            page: c.page,
            ink: c.ink.clone()?,
            scan_sha256: c.scan_sha256.clone(),
            match_score: c.match_score,
            findings: c.findings.len(),
            ink_edits: 0,
            lined_up_by: c.lined_up_by,
        })
    }
}

/// One page's entry in the XMP record.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PageRecord {
    /// Page, 1-based.
    pub page: usize,
    pub scan_sha256: String,
    pub ink_sha256: String,
    #[serde(rename = "match")]
    pub match_score: f64,
    pub findings: usize,
    /// Brush strokes the reviewer used to clear specks from the ink (the
    /// findings above are counted from the scan before any clean-up).
    #[serde(default)]
    pub ink_edits: usize,
    /// What the scan was lined up by. Left out for the corner marks, as in
    /// the records written before there was another way.
    #[serde(default, skip_serializing_if = "LinedUpBy::is_marks")]
    pub lined_up_by: LinedUpBy,
}

/// The layer that holds the ink of `round` (1 is the first).
pub fn layer_name(round: usize) -> String {
    match round {
        0 | 1 => OVERLAY_LAYER.to_owned(),
        n => format!("{OVERLAY_LAYER} {n}"),
    }
}

/// Merges the ink of `pages` into `pdf`, an export or a PDF signed before,
/// and returns the signed PDF.
///
/// # Errors
/// [`SignbackError::Merge`] when the PDF cannot be read, is encrypted, was
/// changed since it was signed, a page is listed twice or does not exist.
pub fn merge(pdf: &[u8], pages: &[SignedPage]) -> Result<Vec<u8>, SignbackError> {
    let fail = |m: String| SignbackError::Merge(m);
    if pages.is_empty() {
        return Err(fail("there is no ink to merge".into()));
    }
    let doc = Document::load_mem(pdf).map_err(|e| fail(format!("could not read the PDF: {e}")))?;
    if doc.is_encrypted() || doc.trailer.get(b"Encrypt").is_ok() {
        return Err(fail("the PDF is encrypted".into()));
    }
    let round = rounds(pdf)?.len() + 1;
    if round > MAX_ROUNDS {
        return Err(fail(format!(
            "this PDF was signed {MAX_ROUNDS} times, the most one PDF can be"
        )));
    }
    let layer = layer_name(round);
    let page_ids = doc.get_pages();
    let mut seen = std::collections::BTreeSet::new();
    for p in pages {
        if !seen.insert(p.page) {
            return Err(fail(format!("page {} is listed twice", p.page + 1)));
        }
        if !page_ids.contains_key(&(p.page as u32 + 1)) {
            return Err(fail(format!("the PDF has no page {}", p.page + 1)));
        }
    }
    let catalog_id = doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .map_err(|_| fail("the PDF has no catalog".into()))?;
    let records: Vec<PageRecord> = pages
        .iter()
        .map(|p| PageRecord {
            page: p.page + 1,
            scan_sha256: p.scan_sha256.clone(),
            ink_sha256: p.ink.sha256(),
            match_score: (p.match_score * 1000.0).round() / 1000.0,
            findings: p.findings,
            ink_edits: p.ink_edits,
            lined_up_by: p.lined_up_by,
        })
        .collect();
    let xmp = new_xmp(&doc, catalog_id, pdf, &records, &layer)?;
    let oc_properties = with_overlay_layer(&doc)?;

    let mut inc = IncrementalDocument::create_from(pdf.to_vec(), doc);
    let err = |e: lopdf::Error| SignbackError::Merge(e.to_string());

    // The layer and the blend mode, shared by all pages.
    let ocg = overlay_ocg_id(&oc_properties)?;
    let nd = &mut inc.new_document;
    nd.set_object(ocg, overlay_ocg(&layer));
    nd.max_id = nd.max_id.max(ocg.0);
    let gs = nd.add_object(Dictionary::from_iter([
        ("Type", Object::Name(b"ExtGState".to_vec())),
        ("BM", Object::Name(b"Multiply".to_vec())),
    ]));
    let open = nd.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));

    for p in pages {
        let page_id = page_ids[&(p.page as u32 + 1)];
        let [x0, _y0, _x1, y1] = shown_box(inc.get_prev_documents(), page_id)
            .ok_or_else(|| fail(format!("page {} has no MediaBox", p.page + 1)))?;
        let image = ink_image(&mut inc.new_document, &p.ink);
        let n = p.page + 1;
        // Names of an earlier round's ink on this page stay its own.
        let (img_name, gs_name, oc_name) = (
            format!("DGSBInk{n}R{round}"),
            format!("DGSBMul{round}"),
            format!("DGSBOC{round}"),
        );
        inc.add_xobject(page_id, img_name.as_bytes(), image)
            .map_err(err)?;
        inc.add_graphics_state(page_id, gs_name.as_bytes(), gs)
            .map_err(err)?;
        add_property(&mut inc, page_id, &oc_name, ocg).map_err(err)?;

        let w = p.ink.w_mm * PT_PER_MM;
        let h = p.ink.h_mm * PT_PER_MM;
        let x = x0 + p.ink.x_mm * PT_PER_MM;
        let y = y1 - (p.ink.y_mm + p.ink.h_mm) * PT_PER_MM;
        let ops = format!(
            "Q\nq\n/OC /{oc_name} BDC\n/Artifact BMC\n/{gs_name} gs\n\
             {w:.3} 0 0 {h:.3} {x:.3} {y:.3} cm\n/{img_name} Do\nEMC\nEMC\nQ\n"
        );
        let mut overlay = Stream::new(Dictionary::new(), ops.into_bytes());
        let _ = overlay.compress();
        let overlay = inc.new_document.add_object(overlay);

        let prev = inc.get_prev_documents();
        let old_contents: Vec<Object> = match prev
            .get_dictionary(page_id)
            .and_then(|d| d.get(b"Contents"))
        {
            Ok(Object::Array(list)) => list.clone(),
            Ok(r @ Object::Reference(id)) => match prev.get_object(*id) {
                Ok(Object::Array(list)) => list.clone(),
                _ => vec![r.clone()],
            },
            _ => Vec::new(),
        };
        let page = inc
            .new_document
            .get_object_mut(page_id)
            .and_then(Object::as_dict_mut)
            .map_err(err)?;
        let mut contents = vec![Object::Reference(open)];
        contents.extend(old_contents);
        contents.push(Object::Reference(overlay));
        page.set("Contents", Object::Array(contents));
        if !page.has(b"Group") {
            page.set(
                "Group",
                Dictionary::from_iter([
                    ("Type", Object::Name(b"Group".to_vec())),
                    ("S", Object::Name(b"Transparency".to_vec())),
                    ("CS", Object::Name(b"DeviceRGB".to_vec())),
                ]),
            );
        }
    }

    // Catalog: layers and metadata.
    inc.opt_clone_object_to_new_document(catalog_id)
        .map_err(err)?;
    let mut meta = Stream::new(
        Dictionary::from_iter([
            ("Type", Object::Name(b"Metadata".to_vec())),
            ("Subtype", Object::Name(b"XML".to_vec())),
        ]),
        xmp.into_bytes(),
    );
    meta.allows_compression = false;
    let meta = inc.new_document.add_object(meta);
    let catalog = inc
        .new_document
        .get_object_mut(catalog_id)
        .and_then(Object::as_dict_mut)
        .map_err(err)?;
    catalog.set("OCProperties", Object::Dictionary(oc_properties));
    catalog.set("Metadata", Object::Reference(meta));

    let mut out = Vec::with_capacity(pdf.len() + 64 * 1024);
    inc.save_to(&mut out)
        .map_err(|e| fail(format!("could not write the PDF: {e}")))?;
    Ok(out)
}

/// One sign-back round of a signed PDF, as [`verify`] found it.
#[derive(Debug, Clone, Serialize)]
pub struct Round {
    /// The first `length_before` bytes hash to what the record says: the file
    /// as it was before this round is still there.
    pub intact: bool,
    /// Those bytes are a readable PDF on their own.
    pub readable: bool,
    pub sha256_before: String,
    pub length_before: usize,
    /// File revisions this round added (1 is the merge; more means that the
    /// file was saved again afterwards).
    pub updates: usize,
    /// The round's layer is listed as locked.
    pub locked: bool,
    pub pages: Vec<PageRecord>,
    pub tool: String,
}

impl Round {
    /// Everything checks out.
    pub fn ok(&self) -> bool {
        self.intact && self.readable && self.updates == 1 && self.locked
    }
}

/// What [`verify`] found.
#[derive(Debug, Clone, Serialize)]
pub struct Verified {
    /// The rounds, the first one first. Never empty.
    pub rounds: Vec<Round>,
    /// The export, and the file as it was before each later round, are
    /// intact.
    pub original_intact: bool,
    /// Of the file before the first round found: the export.
    pub original_sha256: String,
    pub original_length: usize,
    /// They are readable PDFs on their own.
    pub original_readable: bool,
    /// File revisions saved after the export (one for each round; more means
    /// that the file was saved again afterwards).
    pub updates_after_original: usize,
    /// Every round's layer is listed as locked.
    pub overlay_locked: bool,
    /// The program that merged the last round.
    pub tool: String,
    /// SHA-256 of the whole signed file, for your records.
    pub signed_sha256: String,
}

impl Verified {
    /// Everything checks out.
    pub fn ok(&self) -> bool {
        self.rounds.iter().all(Round::ok)
    }

    /// How often the file was saved again by another program.
    pub fn other_updates(&self) -> usize {
        self.updates_after_original
            .saturating_sub(self.rounds.len())
    }

    /// The signed pages of every round, each with its round (1 is the first).
    pub fn pages(&self) -> impl Iterator<Item = (usize, &PageRecord)> {
        let rounds = self.rounds.iter().zip(1..);
        rounds.flat_map(|(r, n)| r.pages.iter().map(move |p| (n, p)))
    }

    /// What does not check out, in a few words.
    fn trouble(&self) -> Option<&'static str> {
        [
            (
                !self.original_intact || !self.original_readable,
                "what was there before signing has changed",
            ),
            (
                self.other_updates() > 0,
                "it was saved again by another program",
            ),
            (!self.overlay_locked, "a layer with ink is not locked"),
            (!self.ok(), "its record is damaged"),
        ]
        .into_iter()
        .find_map(|(bad, what)| bad.then_some(what))
    }
}

/// A sign-back record as it stands in the XMP metadata.
struct Record {
    sha256_before: String,
    length_before: usize,
    pages: Vec<PageRecord>,
    tool: String,
}

/// The sign-back record of `doc`; `None` when it has none.
fn read_record(doc: &Document) -> Result<Option<Record>, SignbackError> {
    let fail = |m: &str| SignbackError::Merge(m.to_string());
    let catalog = doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .map_err(|_| fail("the PDF has no catalog"))?;
    let Some(xmp) = read_xmp(doc, catalog) else {
        return Ok(None);
    };
    let field = |name: &str| {
        let open = format!("<dgsb:{name}>");
        let close = format!("</dgsb:{name}>");
        let i = xmp.find(&open)? + open.len();
        let j = xmp[i..].find(&close)? + i;
        Some(unescape(&xmp[i..j]))
    };
    let (Some(sha), Some(length)) = (field("OriginalSHA256"), field("OriginalLength")) else {
        return Ok(None);
    };
    Ok(Some(Record {
        sha256_before: sha.trim().to_owned(),
        length_before: length
            .trim()
            .parse()
            .map_err(|_| fail("the sign-back record is damaged"))?,
        pages: field("Pages")
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default(),
        tool: field("Tool").unwrap_or_default(),
    }))
}

/// Checks a signed PDF's sign-back record, and those of the rounds before
/// it.
///
/// # Errors
/// [`SignbackError::Merge`] when the file cannot be read or has no
/// sign-back record.
pub fn verify(signed: &[u8]) -> Result<Verified, SignbackError> {
    let doc = Document::load_mem(signed)
        .map_err(|e| SignbackError::Merge(format!("could not read the PDF: {e}")))?;
    let mut record = read_record(&doc)?
        .ok_or_else(|| SignbackError::Merge("this PDF has no sign-back record".into()))?;
    let mut rounds = Vec::new();
    // From the last round back to the export: each one's file is the start
    // of the next one's.
    let mut file = signed;
    loop {
        let before = file.get(..record.length_before);
        let intact = before.is_some_and(|b| sha256_hex(b) == record.sha256_before);
        let opened = before.and_then(|b| Document::load_mem(b).ok());
        rounds.push(Round {
            intact,
            readable: opened.is_some(),
            sha256_before: record.sha256_before,
            length_before: record.length_before,
            updates: before.map_or(0, |b| count(&file[b.len()..], b"startxref")),
            locked: false,
            pages: record.pages,
            tool: record.tool,
        });
        let earlier = opened.as_ref().map(read_record).transpose()?.flatten();
        match (before, earlier) {
            // Each step is shorter than the last, so this ends; the limit is
            // for a file made to take long.
            (Some(b), Some(r)) if b.len() < file.len() && rounds.len() <= MAX_ROUNDS => {
                file = b;
                record = r;
            }
            _ => break,
        }
    }
    rounds.reverse();
    let locked = locked_layers(&doc);
    for (i, r) in rounds.iter_mut().enumerate() {
        r.locked = locked.contains(&layer_name(i + 1));
    }
    Ok(Verified {
        original_intact: rounds.iter().all(|r| r.intact),
        original_sha256: rounds[0].sha256_before.clone(),
        original_length: rounds[0].length_before,
        original_readable: rounds.iter().all(|r| r.readable),
        updates_after_original: rounds.iter().map(|r| r.updates).sum(),
        overlay_locked: rounds.iter().all(|r| r.locked),
        tool: rounds.last().map(|r| r.tool.clone()).unwrap_or_default(),
        signed_sha256: sha256_hex(signed),
        rounds,
    })
}

/// The rounds of a PDF that is to be signed (again): none for an export.
///
/// # Errors
/// [`SignbackError::Merge`] when the PDF cannot be read, or was signed and
/// its record does not check out.
pub fn rounds(pdf: &[u8]) -> Result<Vec<Round>, SignbackError> {
    let doc = Document::load_mem(pdf)
        .map_err(|e| SignbackError::Merge(format!("could not read the PDF: {e}")))?;
    let trouble = match read_record(&doc)? {
        Some(_) => {
            let v = verify(pdf)?;
            match v.trouble() {
                None => return Ok(v.rounds),
                Some(t) => t,
            }
        }
        None if layer_names(&doc).iter().any(|n| n == OVERLAY_LAYER) => {
            "its sign-back record is gone"
        }
        None => return Ok(Vec::new()),
    };
    Err(SignbackError::Merge(format!(
        "This PDF was signed before, and {trouble}. Use the signed PDF as DocuGrid saved it, or \
         the exported PDF."
    )))
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

// ---- Layers ----------------------------------------------------------------

fn deref<'a>(doc: &'a Document, o: &'a Object) -> Option<&'a Object> {
    doc.dereference(o).ok().map(|(_, o)| o)
}

fn oc_properties(doc: &Document) -> Option<&Dictionary> {
    let cat = doc.catalog().ok()?;
    deref(doc, cat.get(b"OCProperties").ok()?)?.as_dict().ok()
}

/// The names of the layers in the list `key` of `dict`.
fn names_in(doc: &Document, dict: &Dictionary, key: &[u8]) -> Vec<String> {
    let list = dict.get(key).ok().and_then(|o| deref(doc, o));
    list.and_then(|o| o.as_array().ok())
        .into_iter()
        .flatten()
        .filter_map(|o| deref(doc, o)?.as_dict().ok())
        .filter_map(|d| d.get(b"Name").ok()?.as_str().ok())
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .collect()
}

fn layer_names(doc: &Document) -> Vec<String> {
    oc_properties(doc).map_or_else(Vec::new, |p| names_in(doc, p, b"OCGs"))
}

/// The layers that the default configuration lists as locked.
fn locked_layers(doc: &Document) -> Vec<String> {
    oc_properties(doc)
        .and_then(|p| deref(doc, p.get(b"D").ok()?)?.as_dict().ok())
        .map_or_else(Vec::new, |d| names_in(doc, d, b"Locked"))
}

fn overlay_ocg(name: &str) -> Object {
    Object::Dictionary(Dictionary::from_iter([
        ("Type", Object::Name(b"OCG".to_vec())),
        (
            "Name",
            Object::String(name.as_bytes().to_vec(), StringFormat::Literal),
        ),
    ]))
}

/// A new, direct `/OCProperties` with the overlay layer added: in `/OCGs`,
/// and in every configuration's `/Order`, `/ON` and `/Locked`. The layer's
/// object id is reserved by giving it the next free number.
fn with_overlay_layer(doc: &Document) -> Result<Dictionary, SignbackError> {
    let ocg = Object::Reference((doc.max_id + 1, 0));
    let resolve_array = |o: Option<&Object>| -> Vec<Object> {
        o.and_then(|o| deref(doc, o))
            .and_then(|o| o.as_array().ok())
            .cloned()
            .unwrap_or_default()
    };
    let add_to_config = |cfg: Option<&Object>| -> Dictionary {
        let mut d = cfg
            .and_then(|o| deref(doc, o))
            .and_then(|o| o.as_dict().ok())
            .cloned()
            .unwrap_or_default();
        if !d.has(b"Name") {
            d.set(
                "Name",
                Object::String(b"Layers".to_vec(), StringFormat::Literal),
            );
        }
        for key in [&b"Order"[..], b"ON", b"Locked"] {
            let mut list = resolve_array(d.get(key).ok());
            list.push(ocg.clone());
            d.set(key, Object::Array(list));
        }
        // A locked layer must never be listed as off.
        if let Ok(off) = d.get(b"OFF") {
            let list: Vec<Object> = resolve_array(Some(off))
                .into_iter()
                .filter(|o| *o != ocg)
                .collect();
            d.set("OFF", Object::Array(list));
        }
        d
    };
    let mut props = oc_properties(doc).cloned().unwrap_or_default();
    let mut ocgs = resolve_array(props.get(b"OCGs").ok());
    ocgs.push(ocg.clone());
    props.set("OCGs", Object::Array(ocgs));
    let d = add_to_config(props.get(b"D").ok());
    props.set("D", Object::Dictionary(d));
    if props.has(b"Configs") {
        let configs: Vec<Object> = resolve_array(props.get(b"Configs").ok())
            .iter()
            .map(|c| Object::Dictionary(add_to_config(Some(c))))
            .collect();
        props.set("Configs", Object::Array(configs));
    }
    Ok(props)
}

fn overlay_ocg_id(props: &Dictionary) -> Result<ObjectId, SignbackError> {
    props
        .get(b"OCGs")
        .and_then(Object::as_array)
        .ok()
        .and_then(|l| l.last())
        .and_then(|o| o.as_reference().ok())
        .ok_or_else(|| SignbackError::Merge("could not add the overlay layer".into()))
}

/// Adds `name` → `target` to the page's `/Resources /Properties`.
fn add_property(
    inc: &mut IncrementalDocument,
    page: ObjectId,
    name: &str,
    target: ObjectId,
) -> lopdf::Result<()> {
    let resources = inc
        .get_or_create_resources(page)
        .and_then(Object::as_dict_mut)?;
    if !resources.has(b"Properties") {
        resources.set("Properties", Dictionary::new());
    }
    let mut props = resources.get_mut(b"Properties")?;
    if let Object::Reference(id) = *props {
        inc.opt_clone_object_to_new_document(id)?;
        props = inc.new_document.get_object_mut(id)?;
    }
    props.as_dict_mut()?.set(name, Object::Reference(target));
    Ok(())
}

// ---- Pages and images ----------------------------------------------------

/// The part of the page that is shown and printed, which the ink was placed
/// on: its crop box, within the media box.
fn shown_box(doc: &Document, page: ObjectId) -> Option<[f64; 4]> {
    let media = page_box(doc, page, b"MediaBox")?;
    let Some(crop) = page_box(doc, page, b"CropBox") else {
        return Some(media);
    };
    let both = [
        media[0].max(crop[0]),
        media[1].max(crop[1]),
        media[2].min(crop[2]),
        media[3].min(crop[3]),
    ];
    Some(if both[0] < both[2] && both[1] < both[3] {
        both
    } else {
        media
    })
}

/// The box `key` of the page, its own or its parent's.
fn page_box(doc: &Document, page: ObjectId, key: &[u8]) -> Option<[f64; 4]> {
    let mut id = page;
    for _ in 0..32 {
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(b) = dict.get(key) {
            let list = deref(doc, b)?.as_array().ok()?;
            if list.len() != 4 {
                return None;
            }
            let mut out = [0.0; 4];
            for (o, v) in out.iter_mut().zip(list) {
                *o = match deref(doc, v)? {
                    Object::Integer(i) => *i as f64,
                    Object::Real(r) => *r,
                    _ => return None,
                };
            }
            let [a, b, c, d] = out;
            return Some([a.min(c), b.min(d), a.max(c), b.max(d)]);
        }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

/// The ink as an 8-bit RGB image with an 8-bit soft mask.
fn ink_image(doc: &mut Document, ink: &Ink) -> ObjectId {
    let n = ink.width_px * ink.height_px;
    let mut rgb = Vec::with_capacity(n * 3);
    let mut alpha = Vec::with_capacity(n);
    for px in ink.rgba.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
        alpha.push(px[3]);
    }
    let base = |cs: &str| {
        Dictionary::from_iter([
            ("Type", Object::Name(b"XObject".to_vec())),
            ("Subtype", Object::Name(b"Image".to_vec())),
            ("Width", Object::Integer(ink.width_px as i64)),
            ("Height", Object::Integer(ink.height_px as i64)),
            ("ColorSpace", Object::Name(cs.as_bytes().to_vec())),
            ("BitsPerComponent", Object::Integer(8)),
        ])
    };
    let mut mask = Stream::new(base("DeviceGray"), alpha);
    let _ = mask.compress();
    let mask = doc.add_object(mask);
    let mut dict = base("DeviceRGB");
    dict.set("SMask", Object::Reference(mask));
    let mut image = Stream::new(dict, rgb);
    let _ = image.compress();
    doc.add_object(image)
}

// ---- XMP -----------------------------------------------------------------

fn read_xmp(doc: &Document, catalog: ObjectId) -> Option<String> {
    let cat = doc.get_dictionary(catalog).ok()?;
    let id = cat.get(b"Metadata").ok()?.as_reference().ok()?;
    let stream = doc.get_object(id).ok()?.as_stream().ok()?;
    let bytes = if stream.dict.has(b"Filter") {
        stream.decompressed_content().ok()?
    } else {
        stream.content.clone()
    };
    String::from_utf8(bytes).ok()
}

fn new_xmp(
    doc: &Document,
    catalog: ObjectId,
    original: &[u8],
    pages: &[PageRecord],
    layer: &str,
) -> Result<String, SignbackError> {
    let mut xmp = read_xmp(doc, catalog).unwrap_or_else(|| {
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
         </rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
            .to_string()
    });
    // The round before has its record in its own part of the file; the
    // schema is declared already.
    let again = take_record(&mut xmp);
    let pages_json =
        serde_json::to_string(pages).map_err(|e| SignbackError::Merge(e.to_string()))?;
    let schema = extension_schema();
    // Declare the schema where PDF/A expects it, if the file has a list.
    if again {
    } else if let Some(i) = xmp.find("</rdf:Bag></pdfaExtension:schemas>") {
        xmp.insert_str(i, &schema);
    } else if xmp.contains("pdfaid:part") {
        // PDF/A without extension schemas: add the list in its own block.
        let block = format!(
            "<rdf:Description rdf:about=\"\" xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\">\
             <pdfaExtension:schemas><rdf:Bag>{schema}</rdf:Bag></pdfaExtension:schemas></rdf:Description>"
        );
        let i = xmp
            .rfind("</rdf:RDF>")
            .ok_or_else(|| SignbackError::Merge("the XMP metadata is damaged".into()))?;
        xmp.insert_str(i, &block);
    }
    let record = format!(
        "{}\
         <dgsb:OriginalSHA256>{}</dgsb:OriginalSHA256>\
         <dgsb:OriginalLength>{}</dgsb:OriginalLength>\
         <dgsb:Pages>{}</dgsb:Pages>\
         <dgsb:OverlayLayer>{}</dgsb:OverlayLayer>\
         <dgsb:Tool>{}</dgsb:Tool>\
         </rdf:Description>",
        record_start(),
        sha256_hex(original),
        original.len(),
        escape(&pages_json),
        escape(layer),
        escape(TOOL),
    );
    let i = xmp
        .rfind("</rdf:RDF>")
        .ok_or_else(|| SignbackError::Merge("the XMP metadata is damaged".into()))?;
    xmp.insert_str(i, &record);
    Ok(xmp)
}

/// Takes the sign-back record out of `xmp`; `false` when it has none.
fn take_record(xmp: &mut String) -> bool {
    const END: &str = "</rdf:Description>";
    let Some(at) = xmp.find(&record_start()) else {
        return false;
    };
    let Some(len) = xmp[at..].find(END) else {
        return false;
    };
    xmp.replace_range(at..at + len + END.len(), "");
    true
}

/// How a sign-back record starts in the XMP metadata.
fn record_start() -> String {
    format!("<rdf:Description rdf:about=\"\" xmlns:dgsb=\"{NAMESPACE}\">")
}

fn extension_schema() -> String {
    let prop = |name: &str, ty: &str, desc: &str| {
        format!(
            "<rdf:li rdf:parseType=\"Resource\"><pdfaProperty:category>internal</pdfaProperty:category>\
             <pdfaProperty:description>{desc}</pdfaProperty:description>\
             <pdfaProperty:name>{name}</pdfaProperty:name>\
             <pdfaProperty:valueType>{ty}</pdfaProperty:valueType></rdf:li>"
        )
    };
    format!(
        "<rdf:li rdf:parseType=\"Resource\" xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\" \
         xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\">\
         <pdfaSchema:schema>DocuGrid sign-back record</pdfaSchema:schema>\
         <pdfaSchema:namespaceURI>{NAMESPACE}</pdfaSchema:namespaceURI>\
         <pdfaSchema:prefix>dgsb</pdfaSchema:prefix>\
         <pdfaSchema:property><rdf:Seq>{}{}{}{}{}</rdf:Seq></pdfaSchema:property></rdf:li>",
        prop(
            "OriginalSHA256",
            "Text",
            "SHA-256 of the PDF before this signing"
        ),
        prop(
            "OriginalLength",
            "Integer",
            "Length in bytes of the PDF before this signing"
        ),
        prop(
            "Pages",
            "Text",
            "JSON list of signed pages with scan and ink SHA-256"
        ),
        prop(
            "OverlayLayer",
            "Text",
            "Name of the layer holding the signed ink"
        ),
        prop("Tool", "Text", "Program that merged the signed ink"),
    )
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
