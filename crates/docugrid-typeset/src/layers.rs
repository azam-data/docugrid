//! PDF layers (optional content groups) after export (blueprint §3 "OCG
//! Layer Injector (lopdf)", §5.2 Publish layer toggles).
//!
//! Typst writes every page as a flat run of marked-content sequences: each
//! tagged piece is `/Span <</MCID n>> BDC … EMC` and every decoration is an
//! `/Artifact … BDC … EMC`. This pass works out which layer each sequence
//! belongs to and wraps it (or a run of neighbouring sequences of the same
//! layer) in `/OC /name BDC … EMC`:
//!
//! * **Tables:** content whose structure element sits inside a `Table`.
//! * **Charts** and **Images:** content inside a `Figure`. Typst tags charts
//!   and pictures the same way, so the compiler lists the document's
//!   figures in order ([`crate::Compiled::figures`]) and the n-th `Figure`
//!   in the structure tree takes the n-th entry. A figure's caption goes
//!   with its figure. A `Figure` inside a paragraph, heading, list or
//!   caption is an inline sparkline: it is not counted, and stays in the
//!   layer of its text.
//! * **Master Pages:** running headers and footers (`/Artifact` with `/Type
//!   /Pagination` and a `/Header` or `/Footer` subtype), and the page's
//!   background with the watermark, borders and lines between page columns
//!   (`/Type /Background`).
//! * **Text:** everything else that is tagged (paragraphs, headings, lists,
//!   equations, contents lists, footnotes).
//!
//! Other artifacts (table rules, leader dots, a table header repeated on the
//! next page) join the layer of the content next to them.
//!
//! The pass edits only the bytes between sequences: it inserts the two
//! operators and never re-encodes the page. It works on the decoded content
//! stream with a small tokenizer that understands strings, names,
//! dictionaries and arrays, and it leaves a page as it is (with a warning)
//! if anything looks unusual, such as inline images or unbalanced marked
//! content. PDF/A-2 rules for optional content are kept: the default
//! configuration has a `/Name`, every group is listed in `/Order`, and no
//! `/AS` entry is written.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use lopdf::{Dictionary, Document, Object, ObjectId};

/// A PDF layer.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Layer {
    /// Paragraphs, headings, lists, equations, contents lists, footnotes.
    Text,
    /// Calculation tables, with their captions.
    Tables,
    /// Charts, with their captions.
    Charts,
    /// Pictures and logos, with their captions.
    Images,
    /// Running headers, footers and page backgrounds (with watermarks and
    /// borders) from the Master Pages.
    MasterChrome,
}

impl Layer {
    /// Every layer, in the order viewers list them.
    pub const ALL: [Self; 5] = [
        Self::Text,
        Self::Tables,
        Self::Charts,
        Self::Images,
        Self::MasterChrome,
    ];

    /// The name a PDF viewer shows in its layers panel.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Tables => "Tables",
            Self::Charts => "Charts",
            Self::Images => "Images",
            Self::MasterChrome => "Master Pages (headers, footers, watermark)",
        }
    }

    /// Short key used by the app and the preview (`text`, `tables`, ...).
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Tables => "tables",
            Self::Charts => "charts",
            Self::Images => "images",
            Self::MasterChrome => "master_chrome",
        }
    }

    /// Resource name used in page `/Properties`.
    fn resource(self) -> &'static [u8] {
        match self {
            Self::Text => b"DGLayerText",
            Self::Tables => b"DGLayerTables",
            Self::Charts => b"DGLayerCharts",
            Self::Images => b"DGLayerImages",
            Self::MasterChrome => b"DGLayerChrome",
        }
    }

    fn from_resource(name: &[u8]) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.resource() == name)
    }
}

/// How layers are written.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LayerOptions {
    /// Write layers at all.
    pub enabled: bool,
    /// Layers switched off when the PDF opens (still printed when switched
    /// on in the viewer; the content stays in the file).
    pub hidden: BTreeSet<Layer>,
    /// Draw the 1 mm sign-back corner marks ([`crate::marks`]) on every
    /// page. They are on no layer, so they are drawn even when `enabled`
    /// is false.
    pub signback_marks: bool,
}

impl Default for LayerOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            hidden: BTreeSet::new(),
            signback_marks: true,
        }
    }
}

/// What the pass did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayerReport {
    /// Layers that received content.
    pub layers: BTreeSet<Layer>,
    /// Non-fatal notes.
    pub warnings: Vec<String>,
}

/// Largest decoded page content the pass will read.
const MAX_CONTENT: usize = 256 * 1024 * 1024;
/// Deepest structure tree the pass walks.
const MAX_DEPTH: usize = 512;

/// Adds layers to a loaded PDF. `figures` lists the layer (Charts or
/// Images) of each figure in document order.
pub(crate) fn apply(
    doc: &mut Document,
    figures: &[Layer],
    options: &LayerOptions,
) -> Result<LayerReport, String> {
    let mut report = LayerReport::default();
    if !options.enabled {
        return Ok(report);
    }
    let structure = Structure::read(doc, figures, &mut report.warnings);
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let mut carry = Layer::Text;
    let mut page_layers: Vec<(ObjectId, BTreeSet<Layer>)> = Vec::new();
    for page in pages {
        let mcids = structure.page_layers(doc, page);
        let streams = content_streams(doc, page);
        let mut used = BTreeSet::new();
        for stream_id in streams {
            let Ok(stream) = doc.get_object(stream_id).and_then(Object::as_stream) else {
                continue;
            };
            let Ok(content) = stream.decompressed_content_with_limit(MAX_CONTENT) else {
                report
                    .warnings
                    .push("a page could not be read for layers".into());
                continue;
            };
            let Some(sequences) = scan(&content) else {
                report.warnings.push(
                    "a page has content the layer pass does not handle; it has no layers".into(),
                );
                continue;
            };
            let resolved = resolve(&sequences, &mcids, &mut carry);
            let rewritten = wrap(&content, &sequences, &resolved, &mut used);
            if let Ok(stream) = doc
                .get_object_mut(stream_id)
                .and_then(Object::as_stream_mut)
            {
                stream.set_plain_content(rewritten);
                let _ = stream.compress();
            }
        }
        report.layers.extend(used.iter().copied());
        page_layers.push((page, used));
    }
    if report.layers.is_empty() {
        return Ok(report);
    }
    let mut groups = BTreeMap::new();
    for layer in &report.layers {
        let mut d = Dictionary::new();
        d.set("Type", Object::Name(b"OCG".to_vec()));
        d.set("Name", Object::string_literal(layer.title()));
        groups.insert(*layer, doc.add_object(d));
    }
    for (page, used) in page_layers {
        if used.is_empty() {
            continue;
        }
        if let Err(e) = add_properties(doc, page, &used, &groups) {
            report.warnings.push(e);
        }
    }
    let refs = |pred: &dyn Fn(Layer) -> bool| -> Vec<Object> {
        groups
            .iter()
            .filter(|(l, _)| pred(**l))
            .map(|(_, id)| Object::Reference(*id))
            .collect()
    };
    let mut config = Dictionary::new();
    config.set("Name", Object::string_literal("DocuGrid layers"));
    config.set("Creator", Object::string_literal("DocuGrid"));
    config.set("BaseState", Object::Name(b"ON".to_vec()));
    config.set("Order", Object::Array(refs(&|_| true)));
    config.set("ON", Object::Array(refs(&|l| !options.hidden.contains(&l))));
    config.set("OFF", Object::Array(refs(&|l| options.hidden.contains(&l))));
    let mut properties = Dictionary::new();
    properties.set("OCGs", Object::Array(refs(&|_| true)));
    properties.set("D", Object::Dictionary(config));
    let catalog = doc.catalog_mut().map_err(|e| e.to_string())?;
    catalog.set("OCProperties", Object::Dictionary(properties));
    Ok(report)
}

/// Every content stream of a page.
fn content_streams(doc: &Document, page: ObjectId) -> Vec<ObjectId> {
    let Ok(dict) = doc.get_dictionary(page) else {
        return Vec::new();
    };
    match dict.get(b"Contents") {
        Ok(Object::Reference(id)) => vec![*id],
        Ok(Object::Array(items)) => items.iter().filter_map(|o| o.as_reference().ok()).collect(),
        _ => Vec::new(),
    }
}

/// Puts the layer groups into the page's `/Resources /Properties`.
fn add_properties(
    doc: &mut Document,
    page: ObjectId,
    used: &BTreeSet<Layer>,
    groups: &BTreeMap<Layer, ObjectId>,
) -> Result<(), String> {
    let fail = || "a page's resources could not take its layers".to_string();
    let resources = doc
        .get_dictionary(page)
        .map_err(|_| fail())?
        .get(b"Resources")
        .cloned()
        .map_err(|_| fail())?;
    let entries: Vec<(Vec<u8>, ObjectId)> = used
        .iter()
        .filter_map(|l| groups.get(l).map(|id| (l.resource().to_vec(), *id)))
        .collect();
    let properties_of = |res: &Dictionary| res.get(b"Properties").ok().cloned();
    let resources_dict: &mut Dictionary = match resources {
        Object::Reference(id) => doc.get_dictionary_mut(id).map_err(|_| fail())?,
        Object::Dictionary(_) => doc
            .get_dictionary_mut(page)
            .map_err(|_| fail())?
            .get_mut(b"Resources")
            .and_then(Object::as_dict_mut)
            .map_err(|_| fail())?,
        _ => return Err(fail()),
    };
    match properties_of(resources_dict) {
        Some(Object::Reference(pid)) => {
            let props = doc.get_dictionary_mut(pid).map_err(|_| fail())?;
            for (name, id) in entries {
                props.set(name, Object::Reference(id));
            }
        }
        Some(Object::Dictionary(_)) => {
            let props = resources_dict
                .get_mut(b"Properties")
                .and_then(Object::as_dict_mut)
                .map_err(|_| fail())?;
            for (name, id) in entries {
                props.set(name, Object::Reference(id));
            }
        }
        None => {
            let mut props = Dictionary::new();
            for (name, id) in entries {
                props.set(name, Object::Reference(id));
            }
            resources_dict.set("Properties", Object::Dictionary(props));
        }
        Some(_) => return Err(fail()),
    }
    Ok(())
}

// ----- the structure tree ---------------------------------------------------

/// The layer of every structure element, and the parent tree.
struct Structure {
    /// Layer per structure element.
    layers: HashMap<ObjectId, Layer>,
    /// Parent-tree entries: key → MCID-indexed element ids.
    parent_tree: HashMap<i64, Vec<Option<ObjectId>>>,
}

impl Structure {
    fn read(doc: &Document, figures: &[Layer], warnings: &mut Vec<String>) -> Self {
        let mut out = Self {
            layers: HashMap::new(),
            parent_tree: HashMap::new(),
        };
        let Ok(root) = doc
            .catalog()
            .and_then(|c| c.get_deref(b"StructTreeRoot", doc))
            .and_then(Object::as_dict)
        else {
            return out;
        };
        let role_map: HashMap<Vec<u8>, Vec<u8>> = root
            .get_deref(b"RoleMap", doc)
            .and_then(Object::as_dict)
            .map(|d| {
                d.iter()
                    .filter_map(|(k, v)| v.as_name().ok().map(|n| (k.clone(), n.to_vec())))
                    .collect()
            })
            .unwrap_or_default();
        let tree = Tree {
            doc,
            role_map: &role_map,
        };
        // Pass 1: figures in reading order.
        let mut figure_ids = Vec::new();
        let mut seen = BTreeSet::new();
        if let Ok(k) = root.get(b"K") {
            tree.collect_figures(k, 0, &mut seen, &mut figure_ids);
        }
        let mut figure_layer: HashMap<ObjectId, Layer> = HashMap::new();
        if figure_ids.len() == figures.len() {
            for (id, layer) in figure_ids.iter().zip(figures) {
                figure_layer.insert(*id, *layer);
            }
        } else {
            if !figure_ids.is_empty() {
                warnings.push(
                    "charts and pictures could not be told apart, so both are on the Images layer"
                        .into(),
                );
            }
            for id in &figure_ids {
                figure_layer.insert(*id, Layer::Images);
            }
        }
        // Pass 2: every element.
        let mut seen = BTreeSet::new();
        if let Ok(k) = root.get(b"K") {
            tree.classify(k, Layer::Text, 0, &figure_layer, &mut seen, &mut out.layers);
        }
        if let Ok(pt) = root.get_deref(b"ParentTree", doc).and_then(Object::as_dict) {
            let mut seen = BTreeSet::new();
            read_number_tree(doc, pt, 0, &mut seen, &mut out.parent_tree);
        }
        out
    }

    /// MCID → layer for one page.
    fn page_layers(&self, doc: &Document, page: ObjectId) -> HashMap<i64, Layer> {
        let key = doc
            .get_dictionary(page)
            .ok()
            .and_then(|d| d.get(b"StructParents").ok())
            .and_then(|o| o.as_i64().ok());
        let mut out = HashMap::new();
        if let Some(entries) = key.and_then(|k| self.parent_tree.get(&k)) {
            for (mcid, element) in entries.iter().enumerate() {
                if let Some(layer) = element.and_then(|e| self.layers.get(&e))
                    && let Ok(mcid) = i64::try_from(mcid)
                {
                    out.insert(mcid, *layer);
                }
            }
        }
        out
    }
}

struct Tree<'a> {
    doc: &'a Document,
    role_map: &'a HashMap<Vec<u8>, Vec<u8>>,
}

impl Tree<'_> {
    /// The standard role of an element (through the role map, a few steps
    /// at most).
    fn role(&self, dict: &Dictionary) -> Vec<u8> {
        let mut role = dict
            .get(b"S")
            .and_then(Object::as_name)
            .map(<[u8]>::to_vec)
            .unwrap_or_default();
        for _ in 0..8 {
            match self.role_map.get(&role) {
                Some(next) if *next != role => role = next.clone(),
                _ => break,
            }
        }
        role
    }

    /// Element children of `k` as `(id, dict)`.
    fn elements<'b>(&'b self, k: &'b Object) -> Vec<(ObjectId, &'b Dictionary)> {
        let items: Vec<&Object> = match k {
            Object::Array(a) => a.iter().collect(),
            other => vec![other],
        };
        items
            .into_iter()
            .filter_map(|o| match o {
                Object::Reference(id) => self
                    .doc
                    .get_dictionary(*id)
                    .ok()
                    .filter(|d| d.has(b"S"))
                    .map(|d| (*id, d)),
                _ => None,
            })
            .collect()
    }

    fn collect_figures(
        &self,
        k: &Object,
        depth: usize,
        seen: &mut BTreeSet<ObjectId>,
        out: &mut Vec<ObjectId>,
    ) {
        if depth > MAX_DEPTH {
            return;
        }
        for (id, dict) in self.elements(k) {
            if !seen.insert(id) {
                continue;
            }
            if self.role(dict) == b"Figure" {
                out.push(id);
                // Figures inside figures belong to the outer one.
                continue;
            }
            if is_text_role(&self.role(dict)) {
                continue;
            }
            if let Ok(child) = dict.get(b"K") {
                self.collect_figures(child, depth + 1, seen, out);
            }
        }
    }

    fn classify(
        &self,
        k: &Object,
        inherited: Layer,
        depth: usize,
        figures: &HashMap<ObjectId, Layer>,
        seen: &mut BTreeSet<ObjectId>,
        out: &mut HashMap<ObjectId, Layer>,
    ) {
        if depth > MAX_DEPTH {
            return;
        }
        let children = self.elements(k);
        // A caption next to a figure goes with that figure.
        let sibling_figure = children.iter().find_map(|(id, _)| figures.get(id).copied());
        for (id, dict) in children {
            if !seen.insert(id) {
                continue;
            }
            let role = self.role(dict);
            let layer = if inherited != Layer::Text {
                inherited
            } else if let Some(l) = figures.get(&id) {
                *l
            } else if role == b"Table" {
                Layer::Tables
            } else if role == b"Caption" {
                sibling_figure.unwrap_or(Layer::Text)
            } else {
                Layer::Text
            };
            out.insert(id, layer);
            if let Ok(child) = dict.get(b"K") {
                self.classify(child, layer, depth + 1, figures, seen, out);
            }
        }
    }
}

/// Whether an element holds a run of text. Charts and pictures stand between
/// these; a `Figure` inside one is a sparkline and stays with its sentence.
fn is_text_role(role: &[u8]) -> bool {
    matches!(
        role,
        b"P" | b"H"
            | b"H1"
            | b"H2"
            | b"H3"
            | b"H4"
            | b"H5"
            | b"H6"
            | b"LI"
            | b"TOC"
            | b"TOCI"
            | b"Note"
            | b"Caption"
            | b"Table"
    )
}

fn read_number_tree(
    doc: &Document,
    node: &Dictionary,
    depth: usize,
    seen: &mut BTreeSet<ObjectId>,
    out: &mut HashMap<i64, Vec<Option<ObjectId>>>,
) {
    if depth > 32 {
        return;
    }
    if let Ok(nums) = node.get_deref(b"Nums", doc).and_then(Object::as_array) {
        for pair in nums.chunks(2) {
            let [key, value] = pair else { continue };
            let Ok(key) = key.as_i64() else { continue };
            let value = doc.dereference(value).map(|(_, v)| v);
            if let Ok(Object::Array(items)) = value {
                out.insert(key, items.iter().map(|o| o.as_reference().ok()).collect());
            }
        }
    }
    if let Ok(kids) = node.get_deref(b"Kids", doc).and_then(Object::as_array) {
        for kid in kids {
            if let Ok(id) = kid.as_reference()
                && seen.insert(id)
                && let Ok(d) = doc.get_dictionary(id)
            {
                read_number_tree(doc, d, depth + 1, seen, out);
            }
        }
    }
}

// ----- the content stream -----------------------------------------------------

/// What a top-level marked-content sequence is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Tagged content with this MCID.
    Tagged(i64),
    /// Header, footer or page background.
    Chrome,
    /// Any other artifact, or marked content without an MCID.
    Other,
    /// An existing optional-content sequence (already layered).
    Layered(Option<Layer>),
}

/// A top-level marked-content sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sequence {
    kind: Kind,
    /// Offset of the operator's first operand.
    start: usize,
    /// Offset just after `EMC`.
    end: usize,
    /// Graphics-state (`q`) and text-object (`BT`) depth before `start`.
    q_before: i64,
    text_before: i64,
    /// The same, after `end`.
    q_after: i64,
    text_after: i64,
    /// Lowest `q` / `BT` depth between the end of the previous sequence and
    /// `start` (for merging with the previous one).
    gap_min_q: i64,
    gap_min_text: i64,
}

/// One token of a content stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tok {
    /// An operand (number, name, string, array, dictionary) with its bytes.
    Operand(usize, usize),
    /// An operator with its bytes.
    Op(usize, usize),
}

fn is_delimiter(b: u8) -> bool {
    matches!(
        b,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c' | b'\0')
}

/// Splits content into operands and operators. `None` for inline images
/// and malformed input.
fn tokenize(c: &[u8]) -> Option<Vec<Tok>> {
    let mut out = Vec::new();
    let mut i = 0;
    // Nesting of arrays and dictionaries: an operand ends when it closes.
    let mut nest: Vec<u8> = Vec::new();
    let mut operand_start = 0;
    while i < c.len() {
        let b = c[i];
        if is_space(b) {
            i += 1;
            continue;
        }
        let start = i;
        match b {
            b'%' => {
                while i < c.len() && c[i] != b'\n' && c[i] != b'\r' {
                    i += 1;
                }
                continue;
            }
            b'(' => {
                let mut level = 0usize;
                loop {
                    let ch = *c.get(i)?;
                    i += 1;
                    match ch {
                        b'\\' => i += 1,
                        b'(' => level += 1,
                        b')' => {
                            level -= 1;
                            if level == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            }
            b'<' if c.get(i + 1) == Some(&b'<') => {
                if nest.is_empty() {
                    operand_start = start;
                }
                nest.push(b'<');
                i += 2;
                continue;
            }
            b'<' => {
                while *c.get(i)? != b'>' {
                    i += 1;
                }
                i += 1;
            }
            b'>' if c.get(i + 1) == Some(&b'>') => {
                if nest.pop() != Some(b'<') {
                    return None;
                }
                i += 2;
                if nest.is_empty() {
                    out.push(Tok::Operand(operand_start, i));
                }
                continue;
            }
            b'[' => {
                if nest.is_empty() {
                    operand_start = start;
                }
                nest.push(b'[');
                i += 1;
                continue;
            }
            b']' => {
                if nest.pop() != Some(b'[') {
                    return None;
                }
                i += 1;
                if nest.is_empty() {
                    out.push(Tok::Operand(operand_start, i));
                }
                continue;
            }
            b'/' => {
                i += 1;
                while i < c.len() && !is_space(c[i]) && !is_delimiter(c[i]) {
                    i += 1;
                }
            }
            b')' | b'>' | b'{' | b'}' => return None,
            _ => {
                while i < c.len() && !is_space(c[i]) && !is_delimiter(c[i]) {
                    i += 1;
                }
                let word = &c[start..i];
                let numeric = word
                    .iter()
                    .all(|ch| ch.is_ascii_digit() || matches!(ch, b'+' | b'-' | b'.'));
                let keyword = matches!(word, b"true" | b"false" | b"null");
                if !numeric && !keyword {
                    if !nest.is_empty() {
                        return None;
                    }
                    if word == b"BI" || word == b"ID" || word == b"EI" {
                        return None;
                    }
                    out.push(Tok::Op(start, i));
                    continue;
                }
            }
        }
        if nest.is_empty() {
            out.push(Tok::Operand(start, i));
        }
    }
    if nest.is_empty() { Some(out) } else { None }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// The integer after `/MCID` in a property list.
fn mcid(props: &[u8]) -> Option<i64> {
    let at = find(props, b"/MCID")? + 5;
    let rest = &props[at..];
    let digits: Vec<u8> = rest
        .iter()
        .skip_while(|b| is_space(**b))
        .take_while(|b| b.is_ascii_digit())
        .copied()
        .collect();
    std::str::from_utf8(&digits).ok()?.parse().ok()
}

/// Finds the top-level marked-content sequences. `None` if the stream
/// cannot be handled safely.
fn scan(c: &[u8]) -> Option<Vec<Sequence>> {
    let toks = tokenize(c)?;
    let mut out = Vec::new();
    let mut depth = 0usize;
    let (mut q, mut text) = (0i64, 0i64);
    let (mut gap_min_q, mut gap_min_text) = (0i64, 0i64);
    let mut operands: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<Sequence> = None;
    for tok in toks {
        let (s, e) = match tok {
            Tok::Operand(s, e) => {
                operands.push((s, e));
                continue;
            }
            Tok::Op(s, e) => (s, e),
        };
        let op = &c[s..e];
        let first = operands.first().map_or(s, |o| o.0);
        match op {
            b"BDC" | b"BMC" => {
                if depth == 0 {
                    let tag = operands.first().map(|(a, b)| &c[*a..*b]).unwrap_or(b"");
                    let props = operands.get(1).map(|(a, b)| &c[*a..*b]).unwrap_or(b"");
                    let kind = if tag == b"/OC" {
                        let name = props.strip_prefix(b"/").unwrap_or(props);
                        Kind::Layered(Layer::from_resource(name))
                    } else if tag == b"/Artifact" {
                        let running = find(props, b"/Pagination").is_some()
                            && (find(props, b"/Header").is_some()
                                || find(props, b"/Footer").is_some());
                        // Typst writes all of a page's background as one.
                        let chrome = running || find(props, b"/Background").is_some();
                        if chrome { Kind::Chrome } else { Kind::Other }
                    } else {
                        mcid(props).map_or(Kind::Other, Kind::Tagged)
                    };
                    open = Some(Sequence {
                        kind,
                        start: first,
                        end: e,
                        q_before: q,
                        text_before: text,
                        q_after: q,
                        text_after: text,
                        gap_min_q,
                        gap_min_text,
                    });
                }
                depth += 1;
            }
            b"EMC" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    let mut seq = open.take()?;
                    seq.end = e;
                    seq.q_after = q;
                    seq.text_after = text;
                    out.push(seq);
                    gap_min_q = q;
                    gap_min_text = text;
                }
            }
            b"q" => q += 1,
            b"Q" => q -= 1,
            b"BT" => text += 1,
            b"ET" => text -= 1,
            _ => {}
        }
        if depth == 0 {
            gap_min_q = gap_min_q.min(q);
            gap_min_text = gap_min_text.min(text);
        }
        operands.clear();
    }
    if depth != 0 || open.is_some() {
        return None;
    }
    Some(out)
}

/// The layer of each sequence (`None` for one that is already layered).
fn resolve(
    sequences: &[Sequence],
    mcids: &HashMap<i64, Layer>,
    carry: &mut Layer,
) -> Vec<Option<Layer>> {
    let mut known: Vec<Option<Layer>> = sequences
        .iter()
        .map(|s| match s.kind {
            Kind::Tagged(m) => Some(mcids.get(&m).copied().unwrap_or(Layer::Text)),
            Kind::Chrome => Some(Layer::MasterChrome),
            Kind::Other | Kind::Layered(_) => None,
        })
        .collect();
    // Neighbouring tagged content (not chrome) decides for the others.
    let anchor = |i: usize| -> Option<Layer> {
        match sequences[i].kind {
            Kind::Tagged(_) => known[i],
            _ => None,
        }
    };
    let n = sequences.len();
    let mut prev: Vec<Option<Layer>> = Vec::with_capacity(n);
    let mut last = None;
    for i in 0..n {
        prev.push(last);
        if let Some(l) = anchor(i) {
            last = Some(l);
        }
    }
    let mut next: Vec<Option<Layer>> = vec![None; n];
    let mut upcoming = None;
    for i in (0..n).rev() {
        next[i] = upcoming;
        if let Some(l) = anchor(i) {
            upcoming = Some(l);
        }
    }
    for i in 0..n {
        if known[i].is_none() && !matches!(sequences[i].kind, Kind::Layered(_)) {
            known[i] = Some(match (prev[i], next[i]) {
                (Some(p), Some(nx)) if p == nx => p,
                (_, Some(nx)) => nx,
                (Some(p), None) => p,
                (None, None) => *carry,
            });
        }
    }
    if let Some(l) = last {
        *carry = l;
    }
    known
}

/// Inserts `/OC` sequences around runs of the same layer.
fn wrap(
    c: &[u8],
    sequences: &[Sequence],
    layers: &[Option<Layer>],
    used: &mut BTreeSet<Layer>,
) -> Vec<u8> {
    // Runs: (layer, first sequence, last sequence).
    let mut runs: Vec<(Layer, usize, usize)> = Vec::new();
    for (i, (seq, layer)) in sequences.iter().zip(layers).enumerate() {
        let Some(layer) = *layer else {
            continue;
        };
        if let Some(run) = runs.last_mut()
            && run.0 == layer
            && run.2 + 1 == i
        {
            let first = &sequences[run.1];
            // Merge only if the graphics state and text object nesting is
            // the same at both ends and never drops below it in between,
            // so the new marked content stays properly nested.
            let ok = seq.gap_min_q >= first.q_before
                && seq.gap_min_text >= first.text_before
                && seq.q_after == first.q_before
                && seq.text_after == first.text_before
                && seq.q_before >= first.q_before
                && seq.text_before >= first.text_before;
            if ok {
                run.2 = i;
                continue;
            }
        }
        runs.push((layer, i, i));
    }
    let mut out = Vec::with_capacity(c.len() + runs.len() * 32);
    let mut at = 0;
    for (layer, first, last) in runs {
        let start = sequences[first].start;
        let end = sequences[last].end;
        out.extend_from_slice(&c[at..start]);
        out.extend_from_slice(b"/OC /");
        out.extend_from_slice(layer.resource());
        out.extend_from_slice(b" BDC\n");
        out.extend_from_slice(&c[start..end]);
        out.extend_from_slice(b"\nEMC");
        at = end;
        used.insert(layer);
    }
    out.extend_from_slice(&c[at..]);
    out
}

// ----- read-back (tests and checks) -----------------------------------------------

/// Which layer each piece of tagged content ended up in, by the structure
/// role of the element that owns it, plus artifact counts. For tests and the
/// export self-check.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayerSummary {
    /// Layer names from `/OCProperties`, in `/Order`.
    pub names: Vec<String>,
    /// Layer names switched off when the file opens.
    pub off: Vec<String>,
    /// Per layer: structure role → number of marked-content sequences.
    pub tagged: BTreeMap<Layer, BTreeMap<String, usize>>,
    /// Tagged sequences outside any layer.
    pub unlayered: usize,
    /// Artifact sequences per layer (header/footer/watermark and others).
    pub artifacts: BTreeMap<Layer, usize>,
}

/// Reads the layers of a PDF this crate wrote.
///
/// # Errors
/// A message if the PDF cannot be read.
pub fn read_layers(pdf: &[u8]) -> Result<LayerSummary, String> {
    let doc = Document::load_mem(pdf).map_err(|e| e.to_string())?;
    let mut summary = LayerSummary::default();
    if let Ok(props) = doc
        .catalog()
        .and_then(|c| c.get_deref(b"OCProperties", &doc))
        .and_then(Object::as_dict)
    {
        let name_of = |o: &Object| -> Option<String> {
            let d = doc.dereference(o).ok()?.1.as_dict().ok()?;
            let raw = d.get(b"Name").ok()?.as_str().ok()?;
            Some(String::from_utf8_lossy(raw).into_owned())
        };
        let list = |key: &[u8]| -> Vec<String> {
            props
                .get_deref(b"D", &doc)
                .and_then(Object::as_dict)
                .and_then(|d| d.get(key))
                .and_then(Object::as_array)
                .map(|a| a.iter().filter_map(name_of).collect())
                .unwrap_or_default()
        };
        summary.names = list(b"Order");
        summary.off = list(b"OFF");
    }
    let mut warnings = Vec::new();
    let structure = Structure::read(&doc, &[], &mut warnings);
    for page in doc.get_pages().into_values() {
        let roles = page_roles(&doc, &structure, page);
        for stream_id in content_streams(&doc, page) {
            let Ok(stream) = doc.get_object(stream_id).and_then(Object::as_stream) else {
                continue;
            };
            let Ok(content) = stream.decompressed_content_with_limit(MAX_CONTENT) else {
                continue;
            };
            read_stream(&content, &roles, &mut summary);
        }
    }
    Ok(summary)
}

fn page_roles(doc: &Document, structure: &Structure, page: ObjectId) -> HashMap<i64, String> {
    let key = doc
        .get_dictionary(page)
        .ok()
        .and_then(|d| d.get(b"StructParents").ok())
        .and_then(|o| o.as_i64().ok());
    let mut out = HashMap::new();
    if let Some(entries) = key.and_then(|k| structure.parent_tree.get(&k)) {
        for (mcid, element) in entries.iter().enumerate() {
            let role = element
                .and_then(|e| doc.get_dictionary(e).ok())
                .and_then(|d| d.get(b"S").ok())
                .and_then(|s| s.as_name().ok())
                .map(|n| String::from_utf8_lossy(n).into_owned());
            if let (Some(role), Ok(m)) = (role, i64::try_from(mcid)) {
                out.insert(m, role);
            }
        }
    }
    out
}

fn read_stream(c: &[u8], roles: &HashMap<i64, String>, summary: &mut LayerSummary) {
    let Some(toks) = tokenize(c) else { return };
    let mut stack: Vec<Option<Layer>> = Vec::new();
    let mut operands: Vec<(usize, usize)> = Vec::new();
    for tok in toks {
        let (s, e) = match tok {
            Tok::Operand(s, e) => {
                operands.push((s, e));
                continue;
            }
            Tok::Op(s, e) => (s, e),
        };
        let op = &c[s..e];
        if op == b"BDC" || op == b"BMC" {
            let tag = operands.first().map(|(a, b)| &c[*a..*b]).unwrap_or(b"");
            let props = operands.get(1).map(|(a, b)| &c[*a..*b]).unwrap_or(b"");
            let current = stack.iter().rev().find_map(|l| *l);
            if tag == b"/OC" {
                let name = props.strip_prefix(b"/").unwrap_or(props);
                stack.push(Layer::from_resource(name));
            } else {
                stack.push(None);
                if tag == b"/Artifact" {
                    if let Some(l) = current {
                        *summary.artifacts.entry(l).or_default() += 1;
                    }
                } else if let Some(m) = mcid(props) {
                    let role = roles.get(&m).cloned().unwrap_or_default();
                    match current {
                        Some(l) => {
                            *summary
                                .tagged
                                .entry(l)
                                .or_default()
                                .entry(role)
                                .or_default() += 1;
                        }
                        None => summary.unlayered += 1,
                    }
                }
            }
        } else if op == b"EMC" {
            stack.pop();
        }
        operands.clear();
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const PAGE: &[u8] = b"/Artifact<</Type/Pagination/Subtype/Header>>BDC\nq BT (a) Tj ET Q\nEMC/Span<</MCID 0>>BDC\nq BT (b\\)\\() Tj ET Q\nEMC/Artifact<</Type/Layout>>BDC\nq 0 0 m 1 1 l S Q\nEMC/Span<</MCID 1>>BDC\nq [(x)-20(y)]TJ Q\nEMC\n/Span<</MCID 2>>BDC q EMC Q";

    #[test]
    fn finds_top_level_sequences() {
        let seqs = scan(PAGE).unwrap();
        assert_eq!(seqs.len(), 5);
        assert_eq!(seqs[0].kind, Kind::Chrome);
        assert_eq!(seqs[1].kind, Kind::Tagged(0));
        assert_eq!(seqs[2].kind, Kind::Other);
        assert_eq!(seqs[3].kind, Kind::Tagged(1));
        assert_eq!(seqs[4].kind, Kind::Tagged(2));
        assert!(PAGE[seqs[1].start..].starts_with(b"/Span"));
        assert!(PAGE[..seqs[1].end].ends_with(b"EMC"));
    }

    #[test]
    fn wraps_runs_and_keeps_bytes() {
        let seqs = scan(PAGE).unwrap();
        let mut mcids = HashMap::new();
        mcids.insert(0, Layer::Tables);
        mcids.insert(1, Layer::Tables);
        mcids.insert(2, Layer::Tables);
        let mut carry = Layer::Text;
        let layers = resolve(&seqs, &mcids, &mut carry);
        assert_eq!(layers[2], Some(Layer::Tables));
        let mut used = BTreeSet::new();
        let out = wrap(PAGE, &seqs, &layers, &mut used);
        let text = String::from_utf8_lossy(&out);
        // Header alone; MCID 0, the rule and MCID 1 in one run; MCID 2 is
        // followed by an unbalanced Q, so it opens a run of its own.
        assert_eq!(text.matches("/OC /DGLayerChrome BDC").count(), 1);
        assert_eq!(text.matches("/OC /DGLayerTables BDC").count(), 2);
        // Removing what was inserted gives back the original.
        let back = text
            .replace("/OC /DGLayerChrome BDC\n", "")
            .replace("/OC /DGLayerTables BDC\n", "")
            .replace("\nEMC", "");
        let original = String::from_utf8_lossy(PAGE).replace("\nEMC", "");
        assert_eq!(back, original);
        assert!(scan(&out).is_some());
    }

    #[test]
    fn refuses_inline_images_and_bad_nesting() {
        assert!(scan(b"BI /W 1 /H 1 ID x EI").is_none());
        assert!(scan(b"/Span<</MCID 0>>BDC").is_none());
        assert!(scan(b"EMC").is_none());
        assert!(scan(b"(unterminated").is_none());
    }

    #[test]
    fn mcid_parsing() {
        assert_eq!(mcid(b"<</MCID 12>>"), Some(12));
        assert_eq!(mcid(b"<</Lang (en)/MCID 3>>"), Some(3));
        assert_eq!(mcid(b"<</ActualText (x)>>"), None);
    }
}
