//! Joins the PDFs of a report laid out in pieces ([`crate::chunks`]) into
//! one tagged PDF.
//!
//! The first piece's file is the base: its catalogue, document info, XMP
//! metadata, output intent and file ID stay. Every later piece's objects
//! are renumbered past the base's and copied in, and the parts of the
//! catalogue that list things by page or by structure are joined:
//!
//! * pages are added to the base's page tree;
//! * the pieces' structure trees become one, under one `Document` element;
//!   the parent tree, element IDs (table headers point at them) and role
//!   map are joined, with keys moved so none clash;
//! * named destinations and page labels are joined; the bookmarks are
//!   rebuilt as one tree from the headings' levels;
//! * a link to a block in another piece (`dgd-goto:<id>`) becomes a link
//!   to the place that block landed, named as Typst names its own links.
//!
//! Each piece embeds the fonts it uses, so a font used across pieces is in
//! the file more than once (only the glyphs each piece draws).
//!
//! The documents of a group ([`crate::group`]) are joined the same way
//! ([`join_group`]). Two of them may have blocks with the same id, so each
//! one's destinations get names of their own; its bookmarks go under one with
//! its title.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{BuildHasher, RandomState};

use lopdf::{Dictionary, Document, Object, ObjectId, StringFormat};

use crate::TypesetError;
use crate::chunks::{ChunkPlan, ElemKind, PieceInfo};
use crate::group::{JoinPart, goal};

const GOTO: &[u8] = b"dgd-goto:";
const PHANTOM: &[u8] = b"dgp:";
const MAX_DEPTH: usize = 64;

fn fail(what: impl std::fmt::Display) -> TypesetError {
    TypesetError::Export(vec![format!("could not join the pages: {what}")])
}

/// What one piece's catalogue holds that the join needs.
#[derive(Default)]
struct Parts {
    pages: Vec<ObjectId>,
    doc_kids: Vec<Object>,
    parent_nums: Vec<(i64, Object)>,
    next_key: i64,
    ids: Vec<(Vec<u8>, Object)>,
    dests: Vec<(Vec<u8>, Object)>,
    labels: Option<Vec<(i64, Object)>>,
    outline: Vec<(ObjectId, usize)>,
    role_map: Dictionary,
}

fn deref<'a>(doc: &'a Document, o: &'a Object) -> Option<&'a Object> {
    doc.dereference(o).ok().map(|(_, o)| o)
}

fn dict_at<'a>(doc: &'a Document, d: &'a Dictionary, key: &[u8]) -> Option<&'a Dictionary> {
    deref(doc, d.get(key).ok()?)?.as_dict().ok()
}

/// The entries of a number or name tree, in tree order.
fn read_tree(
    doc: &Document,
    node: &Dictionary,
    key: &[u8],
    out: &mut Vec<(Object, Object)>,
    depth: usize,
) {
    if depth > MAX_DEPTH {
        return;
    }
    if let Some(Object::Array(items)) = node.get(key).ok().and_then(|o| deref(doc, o)) {
        for pair in items.chunks(2) {
            if let [k, v] = pair {
                out.push((k.clone(), v.clone()));
            }
        }
    }
    if let Some(Object::Array(kids)) = node.get(b"Kids").ok().and_then(|o| deref(doc, o)) {
        for kid in kids {
            if let Some(Object::Dictionary(d)) = deref(doc, kid) {
                read_tree(doc, d, key, out, depth + 1);
            }
        }
    }
}

fn read_parts(doc: &Document) -> Result<Parts, TypesetError> {
    let catalog = doc.catalog().map_err(fail)?;
    let mut parts = Parts {
        pages: doc.get_pages().into_values().collect(),
        ..Parts::default()
    };
    if let Some(root) = dict_at(doc, catalog, b"StructTreeRoot") {
        if let Some(k) = root.get(b"K").ok().and_then(|o| deref(doc, o)) {
            let top: Vec<Object> = match k {
                Object::Array(a) => a.clone(),
                other => vec![other.clone()],
            };
            // Typst writes one `Document` element holding everything.
            let document = top
                .first()
                .and_then(|o| deref(doc, o))
                .and_then(|o| o.as_dict().ok());
            if let (1, Some(d)) = (top.len(), document)
                && d.get(b"S").ok().and_then(|s| s.as_name().ok()) == Some(b"Document".as_slice())
            {
                parts.doc_kids = match d.get(b"K").ok().and_then(|o| deref(doc, o)) {
                    Some(Object::Array(a)) => a.clone(),
                    Some(other) => vec![other.clone()],
                    None => Vec::new(),
                };
            } else {
                parts.doc_kids = top;
            }
        }
        if let Some(tree) = dict_at(doc, root, b"ParentTree") {
            let mut raw = Vec::new();
            read_tree(doc, tree, b"Nums", &mut raw, 0);
            parts.parent_nums = raw
                .into_iter()
                .filter_map(|(k, v)| Some((k.as_i64().ok()?, v)))
                .collect();
        }
        parts.next_key = root
            .get(b"ParentTreeNextKey")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or_else(|| {
                parts
                    .parent_nums
                    .iter()
                    .map(|(k, _)| k + 1)
                    .max()
                    .unwrap_or(0)
            });
        if let Some(tree) = dict_at(doc, root, b"IDTree") {
            let mut raw = Vec::new();
            read_tree(doc, tree, b"Names", &mut raw, 0);
            parts.ids = raw
                .into_iter()
                .filter_map(|(k, v)| Some((k.as_str().ok()?.to_vec(), v)))
                .collect();
        }
        if let Some(map) = dict_at(doc, root, b"RoleMap") {
            parts.role_map = map.clone();
        }
    }
    if let Some(tree) = dict_at(doc, catalog, b"Names").and_then(|n| dict_at(doc, n, b"Dests")) {
        let mut raw = Vec::new();
        read_tree(doc, tree, b"Names", &mut raw, 0);
        parts.dests = raw
            .into_iter()
            .filter_map(|(k, v)| Some((k.as_str().ok()?.to_vec(), v)))
            .filter(|(k, _)| !k.starts_with(PHANTOM))
            .collect();
    }
    if let Some(tree) = dict_at(doc, catalog, b"PageLabels") {
        let mut raw = Vec::new();
        read_tree(doc, tree, b"Nums", &mut raw, 0);
        parts.labels = Some(
            raw.into_iter()
                .filter_map(|(k, v)| Some((k.as_i64().ok()?, v)))
                .collect(),
        );
    }
    if let Some(Object::Reference(first)) =
        dict_at(doc, catalog, b"Outlines").and_then(|o| o.get(b"First").ok())
    {
        walk_outline(doc, *first, 0, &mut parts.outline, &mut Vec::new());
    }
    Ok(parts)
}

fn walk_outline(
    doc: &Document,
    first: ObjectId,
    depth: usize,
    out: &mut Vec<(ObjectId, usize)>,
    seen: &mut Vec<ObjectId>,
) {
    let mut next = Some(first);
    while let Some(id) = next {
        if depth > MAX_DEPTH || seen.contains(&id) || out.len() > 1_000_000 {
            return;
        }
        seen.push(id);
        let Ok(item) = doc.get_dictionary(id) else {
            return;
        };
        out.push((id, depth));
        if let Ok(Object::Reference(child)) = item.get(b"First") {
            walk_outline(doc, *child, depth + 1, out, seen);
        }
        next = match item.get(b"Next") {
            Ok(Object::Reference(n)) => Some(*n),
            _ => None,
        };
    }
}

/// What a piece's names get at their end, so that none clash.
struct Rename {
    /// The IDs of the structure's elements.
    ids: Vec<u8>,
    /// The destinations; the pieces of one report share theirs.
    dests: Vec<u8>,
}

/// Moves structure-parent keys by `by` and renames element IDs and
/// destinations in one piece's objects.
fn shift(object: &mut Object, by: i64, names: &Rename, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    let dict = match object {
        Object::Dictionary(d) => d,
        Object::Stream(s) => &mut s.dict,
        Object::Array(a) => {
            for o in a {
                shift(o, by, names, depth + 1);
            }
            return;
        }
        _ => return,
    };
    for key in [b"StructParent".as_slice(), b"StructParents".as_slice()] {
        if let Ok(Object::Integer(n)) = dict.get_mut(key) {
            *n += by;
        }
    }
    if !names.dests.is_empty() {
        // A link, a bookmark (`Dest`) and an action (`D`) name where they go.
        for key in [b"Dest".as_slice(), b"D".as_slice()] {
            if let Ok(Object::String(name, _)) = dict.get_mut(key) {
                name.extend_from_slice(&names.dests);
            }
        }
    }
    if !names.ids.is_empty() {
        let is_elem = dict.has(b"S") && dict.has(b"P");
        if is_elem && let Ok(Object::String(id, _)) = dict.get_mut(b"ID") {
            id.extend_from_slice(&names.ids);
        }
        if let Ok(Object::Array(headers)) = dict.get_mut(b"Headers") {
            for h in headers {
                if let Object::String(s, _) = h {
                    s.extend_from_slice(&names.ids);
                }
            }
        }
    }
    for (_, v) in dict.iter_mut() {
        if matches!(v, Object::Dictionary(_) | Object::Array(_)) {
            shift(v, by, names, depth + 1);
        }
    }
}

fn num_array(entries: Vec<(i64, Object)>) -> Object {
    let mut out = Vec::with_capacity(entries.len() * 2);
    for (k, v) in entries {
        out.push(Object::Integer(k));
        out.push(v);
    }
    Object::Array(out)
}

fn name_array(entries: Vec<(Vec<u8>, Object)>) -> Object {
    let mut out = Vec::with_capacity(entries.len() * 2);
    for (k, v) in entries {
        out.push(Object::String(k, StringFormat::Literal));
        out.push(v);
    }
    Object::Array(out)
}

/// PDFs joined into one, but for its bookmarks and the links between them.
struct Joined {
    pdf: Document,
    pages: Vec<ObjectId>,
    /// How many of them each file had.
    counts: Vec<usize>,
    /// The bookmarks of each file, with how deep they were.
    outlines: Vec<Vec<(ObjectId, usize)>>,
}

impl Joined {
    /// Page `page`, from 1, of file `k`.
    fn page(&self, k: usize, page: usize) -> Option<ObjectId> {
        let before: usize = self.counts.get(..k)?.iter().sum();
        self.pages.get(before + page.checked_sub(1)?).copied()
    }
}

/// Joins the pieces' PDFs (Typst's own output, in order).
pub(crate) fn merge(
    raws: Vec<Vec<u8>>,
    plan: &ChunkPlan,
    infos: &[PieceInfo],
) -> Result<Document, TypesetError> {
    let mut joined = join(raws, |k| Rename {
        ids: format!(".{k}").into_bytes(),
        dests: Vec::new(),
    })?;
    // Bookmarks: the pieces' items in order, nested by heading level.
    let mut items: Vec<(ObjectId, usize)> = Vec::new();
    for (k, piece_items) in std::mem::take(&mut joined.outlines).into_iter().enumerate() {
        let levels: Vec<usize> = plan
            .elems
            .iter()
            .filter(|e| e.piece == k)
            .filter_map(|e| match e.kind {
                ElemKind::Heading { level, .. } => Some(usize::from(level)),
                _ => None,
            })
            .collect();
        if levels.len() == piece_items.len() {
            items.extend(piece_items.iter().zip(levels).map(|((id, _), l)| (*id, l)));
        } else {
            items.extend(piece_items.iter().map(|(id, d)| (*id, d + 1)));
        }
    }
    set_outline(&mut joined.pdf, &items)?;

    // Links to other pieces.
    let mut goals = HashMap::new();
    for e in &plan.elems {
        let Some(l) = infos.get(e.piece).and_then(|i| i.landed.get(&e.id)) else {
            continue;
        };
        let Some(page) = joined.page(e.piece, l.page) else {
            continue;
        };
        goals.insert(
            e.id.as_bytes().to_vec(),
            Goal {
                page,
                x: l.x,
                y: l.y,
                alt: l.alt(&e.kind),
            },
        );
    }
    resolve_links(&mut joined.pdf, &goals);
    joined.pdf.prune_objects();
    Ok(joined.pdf)
}

/// Joins the PDFs of the documents of a group, called `title`.
pub(crate) fn join_group(
    pdfs: Vec<Vec<u8>>,
    title: &str,
    parts: &[JoinPart],
) -> Result<Document, TypesetError> {
    let mut joined = join(pdfs, |k| Rename {
        ids: format!(".doc{k}").into_bytes(),
        dests: format!(".doc{k}").into_bytes(),
    })?;
    let mut items = Vec::new();
    let mut goals = HashMap::new();
    let own = parts.iter().filter(|p| p.title.is_none()).count();
    let outlines = std::mem::take(&mut joined.outlines);
    for (k, (part, outline)) in parts.iter().zip(outlines).enumerate() {
        let Some(title) = &part.title else {
            continue;
        };
        let first = joined
            .page(k, 1)
            .ok_or_else(|| fail("a document without pages"))?;
        let top = Object::Real(page_height(&joined.pdf, first).unwrap_or(A4_HEIGHT));
        let item = joined.pdf.add_object(Dictionary::from_iter([
            ("Title", words(title)),
            ("Dest", place(first, Object::Real(0.0), top)),
        ]));
        items.push((item, 0));
        items.extend(outline.into_iter().map(|(id, depth)| (id, depth + 1)));
        goals.insert(
            goal(k - own, None).into_bytes(),
            Goal {
                page: first,
                x: 0.0,
                y: 0.0,
                alt: title.clone(),
            },
        );
        for h in &part.headings {
            if let Some(page) = joined.page(k, h.page) {
                goals.insert(
                    goal(k - own, Some(&h.id)).into_bytes(),
                    Goal {
                        page,
                        x: f64::from(h.x) / 10.0,
                        y: f64::from(h.y) / 10.0,
                        alt: h.alt.clone(),
                    },
                );
            }
        }
    }
    set_outline(&mut joined.pdf, &items)?;
    resolve_links(&mut joined.pdf, &goals);
    set_title(&mut joined.pdf, title)?;
    share_alike(&mut joined.pdf);
    joined.pdf.prune_objects();
    Ok(joined.pdf)
}

/// The objects that several documents may have alike: pictures, colour
/// profiles, the colour spaces that name them, and the files of fonts.
fn shared_kinds(doc: &Document) -> BTreeSet<ObjectId> {
    let named = |(id, object): (&ObjectId, &Object)| match object {
        Object::Stream(s) => {
            let kind = s.dict.get(b"Subtype").and_then(Object::as_name);
            let profile = s.dict.has(b"N") && !s.dict.has(b"Type");
            (kind.is_ok_and(|k| k == b"Image") || profile).then_some(*id)
        }
        Object::Array(a) => {
            let space = a.first().and_then(|o| o.as_name().ok());
            space.is_some_and(|s| s == b"ICCBased").then_some(*id)
        }
        Object::Dictionary(d) => [&b"FontFile"[..], b"FontFile2", b"FontFile3"]
            .into_iter()
            .find_map(|k| d.get(k).and_then(Object::as_reference).ok()),
        _ => None,
    };
    doc.objects.iter().filter_map(named).collect()
}

/// Whether two objects say the same, wherever they were in their files.
fn is_alike(a: &Object, b: &Object) -> bool {
    match (a, b) {
        (Object::Stream(a), Object::Stream(b)) => a.dict == b.dict && a.content == b.content,
        _ => a == b,
    }
}

/// Has pictures, fonts and colour profiles that are alike, such as the logo
/// on each copy of a mail merge, stand in the file once.
fn share_alike(doc: &mut Document) {
    let hasher = RandomState::new();
    // A picture points to its mask, that to its colour space, and that to a
    // profile: each can be alike only once what it points to is one.
    for _ in 0..4 {
        let mut kept: HashMap<u64, Vec<ObjectId>> = HashMap::new();
        let mut same: HashMap<ObjectId, ObjectId> = HashMap::new();
        for id in shared_kinds(doc) {
            let Some(object) = doc.objects.get(&id) else {
                continue;
            };
            let content = object.as_stream().map_or(&[][..], |s| &s.content);
            let others = kept.entry(hasher.hash_one(content)).or_default();
            let known = others
                .iter()
                .find(|k| doc.objects.get(k).is_some_and(|k| is_alike(k, object)));
            match known {
                Some(known) => {
                    same.insert(id, *known);
                }
                None => others.push(id),
            }
        }
        if same.is_empty() {
            return;
        }
        doc.objects.retain(|id, _| !same.contains_key(id));
        for object in doc.objects.values_mut() {
            point_to(object, &same, 0);
        }
    }
}

/// Has references in `object` to a key of `same` go to its value.
fn point_to(object: &mut Object, same: &HashMap<ObjectId, ObjectId>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    let dict = match object {
        Object::Reference(id) => {
            if let Some(kept) = same.get(id) {
                *id = *kept;
            }
            return;
        }
        Object::Array(a) => {
            for o in a {
                point_to(o, same, depth + 1);
            }
            return;
        }
        Object::Dictionary(d) => d,
        Object::Stream(s) => &mut s.dict,
        _ => return,
    };
    for (_, v) in dict.iter_mut() {
        point_to(v, same, depth + 1);
    }
}

/// Joins PDF files, in order. The names of the `k`th one get the ends that
/// `rename` gives; those of the first stay.
fn join(raws: Vec<Vec<u8>>, rename: impl Fn(usize) -> Rename) -> Result<Joined, TypesetError> {
    // Each piece's bytes are dropped as soon as it is read.
    let mut raws = raws.into_iter();
    let first = raws.next().ok_or_else(|| fail("no pieces"))?;
    let mut base = Document::load_mem(&first).map_err(fail)?;
    drop(first);
    let mut all = read_parts(&base)?;
    let mut outlines = vec![std::mem::take(&mut all.outline)];
    let mut labels: Vec<Option<Vec<(i64, Object)>>> = vec![all.labels.take()];
    let mut page_counts = vec![all.pages.len()];
    let mut next_key = all.next_key;
    for (k, raw) in raws.enumerate() {
        let k = k + 1;
        let mut piece = Document::load_mem(&raw).map_err(fail)?;
        drop(raw);
        piece.renumber_objects_with(base.max_id + 1);
        let by = next_key;
        let names = rename(k);
        for object in piece.objects.values_mut() {
            shift(object, by, &names, 0);
        }
        let mut p = read_parts(&piece)?;
        page_counts.push(p.pages.len());
        all.pages.append(&mut p.pages);
        all.doc_kids.append(&mut p.doc_kids);
        all.parent_nums
            .extend(p.parent_nums.into_iter().map(|(n, v)| (n + by, v)));
        next_key += p.next_key;
        all.ids.extend(p.ids.into_iter().map(|(mut n, v)| {
            n.extend_from_slice(&names.ids);
            (n, v)
        }));
        for (mut name, v) in p.dests {
            name.extend_from_slice(&names.dests);
            if !all.dests.iter().any(|(n, _)| *n == name) {
                all.dests.push((name, v));
            }
        }
        for (role, v) in p.role_map {
            if !all.role_map.has(&role) {
                all.role_map.set(role, v);
            }
        }
        outlines.push(p.outline);
        labels.push(p.labels);
        base.max_id = base.max_id.max(piece.max_id);
        base.objects.append(&mut piece.objects);
    }

    // Pages.
    let pages_root = match base.catalog().map_err(fail)?.get(b"Pages") {
        Ok(Object::Reference(r)) => *r,
        _ => return Err(fail("no page tree")),
    };
    for page in &all.pages {
        if let Ok(d) = base.get_dictionary_mut(*page) {
            d.set("Parent", Object::Reference(pages_root));
        }
    }
    {
        let root = base.get_dictionary_mut(pages_root).map_err(fail)?;
        root.set(
            "Kids",
            Object::Array(all.pages.iter().map(|p| Object::Reference(*p)).collect()),
        );
        root.set("Count", Object::Integer(all.pages.len() as i64));
    }

    // Structure tree.
    let struct_root = match base.catalog().map_err(fail)?.get(b"StructTreeRoot") {
        Ok(Object::Reference(r)) => Some(*r),
        _ => None,
    };
    if let Some(root_id) = struct_root {
        let doc_elem = match base.get_dictionary(root_id).map_err(fail)?.get(b"K") {
            Ok(Object::Array(a)) if a.len() == 1 => match a[0] {
                Object::Reference(r) => Some(r),
                _ => None,
            },
            Ok(Object::Reference(r)) => Some(*r),
            _ => None,
        };
        let parent = doc_elem.unwrap_or(root_id);
        for kid in &all.doc_kids {
            if let Object::Reference(r) = kid
                && let Ok(d) = base.get_dictionary_mut(*r)
                && d.has(b"S")
            {
                d.set("P", Object::Reference(parent));
            }
        }
        if let Some(e) = doc_elem {
            base.get_dictionary_mut(e)
                .map_err(fail)?
                .set("K", Object::Array(std::mem::take(&mut all.doc_kids)));
        }
        let mut nums = std::mem::take(&mut all.parent_nums);
        nums.sort_by_key(|(k, _)| *k);
        let mut ids = std::mem::take(&mut all.ids);
        ids.sort_by(|a, b| a.0.cmp(&b.0));
        ids.dedup_by(|a, b| a.0 == b.0);
        let parent_tree = base.add_object(Dictionary::from_iter([("Nums", num_array(nums))]));
        let id_tree = base.add_object(Dictionary::from_iter([("Names", name_array(ids))]));
        let role_map = std::mem::take(&mut all.role_map);
        let root = base.get_dictionary_mut(root_id).map_err(fail)?;
        if doc_elem.is_none() {
            root.set("K", Object::Array(std::mem::take(&mut all.doc_kids)));
        }
        root.set("ParentTree", Object::Reference(parent_tree));
        root.set("ParentTreeNextKey", Object::Integer(next_key));
        root.set("IDTree", Object::Reference(id_tree));
        if !role_map.is_empty() {
            root.set("RoleMap", Object::Dictionary(role_map));
        }
    }

    // Named destinations.
    let mut dests = std::mem::take(&mut all.dests);
    dests.sort_by(|a, b| a.0.cmp(&b.0));
    let dest_tree = (!dests.is_empty())
        .then(|| base.add_object(Dictionary::from_iter([("Names", name_array(dests))])));

    // Page labels.
    let labels_obj = if labels.iter().any(Option::is_some) {
        let mut nums = Vec::new();
        let mut offset = 0i64;
        for (l, count) in labels.into_iter().zip(&page_counts) {
            match l {
                Some(entries) => {
                    nums.extend(entries.into_iter().map(|(k, v)| (k + offset, v)));
                }
                None => nums.push((offset, Object::Dictionary(Dictionary::new()))),
            }
            offset += *count as i64;
        }
        nums.sort_by_key(|(k, _)| *k);
        nums.dedup_by(|a, b| a.0 == b.0);
        Some(base.add_object(Dictionary::from_iter([("Nums", num_array(nums))])))
    } else {
        None
    };

    {
        let catalog = base.catalog_mut().map_err(fail)?;
        if let Some(tree) = dest_tree {
            let mut names = match catalog.get(b"Names") {
                Ok(Object::Dictionary(d)) => d.clone(),
                _ => Dictionary::new(),
            };
            names.set("Dests", Object::Reference(tree));
            catalog.set("Names", Object::Dictionary(names));
        }
        if let Some(l) = labels_obj {
            catalog.set("PageLabels", Object::Reference(l));
        }
    }
    Ok(Joined {
        pdf: base,
        pages: all.pages,
        counts: page_counts,
        outlines,
    })
}

/// Makes `items` the bookmarks of `doc`, each with how deep it is.
fn set_outline(doc: &mut Document, items: &[(ObjectId, usize)]) -> Result<(), TypesetError> {
    let root = rebuild_outline(doc, items)?;
    let catalog = doc.catalog_mut().map_err(fail)?;
    match root {
        Some(root) => catalog.set("Outlines", Object::Reference(root)),
        None => {
            catalog.remove(b"Outlines");
        }
    }
    Ok(())
}

/// `text` as a PDF has the words it shows by itself.
fn words(text: &str) -> Object {
    if text.is_ascii() {
        return Object::string_literal(text);
    }
    let mut bytes = vec![0xFE, 0xFF];
    bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
    Object::String(bytes, StringFormat::Literal)
}

/// Gives `doc` another title, where the file says it: PDF/A wants both
/// places to say the same.
fn set_title(doc: &mut Document, title: &str) -> Result<(), TypesetError> {
    let info = doc.trailer.get(b"Info").and_then(Object::as_reference);
    if let Ok(info) = info {
        let info = doc.get_dictionary_mut(info).map_err(fail)?;
        info.set("Title", words(title));
    }
    let metadata = doc
        .catalog()
        .and_then(|c| c.get(b"Metadata"))
        .and_then(Object::as_reference);
    let Ok(metadata) = metadata else {
        return Ok(());
    };
    let stream = doc
        .get_object_mut(metadata)
        .and_then(Object::as_stream_mut)
        .map_err(fail)?;
    let xmp = std::str::from_utf8(&stream.content).map_err(fail)?;
    let escaped = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let renamed = xmp.split_once("<dc:title>").and_then(|(before, rest)| {
        let (old, after) = rest.split_once("</dc:title>")?;
        let from = old.find("<rdf:li")?;
        let from = from + old[from..].find('>')? + 1;
        let to = old.find("</rdf:li>")?;
        let (start, end) = (old.get(..from)?, old.get(to..)?);
        Some(format!(
            "{before}<dc:title>{start}{escaped}{end}</dc:title>{after}"
        ))
    });
    let renamed = renamed.ok_or_else(|| fail("the file does not say its title"))?;
    stream.set_plain_content(renamed.into_bytes());
    Ok(())
}

fn rebuild_outline(
    doc: &mut Document,
    items: &[(ObjectId, usize)],
) -> Result<Option<ObjectId>, TypesetError> {
    if items.is_empty() {
        return Ok(None);
    }
    let root = match doc.catalog().map_err(fail)?.get(b"Outlines") {
        Ok(Object::Reference(r)) => *r,
        _ => doc.add_object(Dictionary::from_iter([(
            "Type",
            Object::Name(b"Outlines".to_vec()),
        )])),
    };
    // Parent of each item: the last earlier item of a lower level.
    let mut parent: Vec<Option<usize>> = Vec::with_capacity(items.len());
    let mut stack: Vec<usize> = Vec::new();
    for (i, (_, level)) in items.iter().enumerate() {
        while let Some(&top) = stack.last() {
            if items[top].1 >= *level {
                stack.pop();
            } else {
                break;
            }
        }
        parent.push(stack.last().copied());
        stack.push(i);
    }
    let mut kids: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
    for (i, p) in parent.iter().enumerate() {
        kids.entry(*p).or_default().push(i);
    }
    let id_of = |p: Option<usize>| p.map_or(root, |i| items[i].0);
    let mut edits: BTreeMap<ObjectId, Vec<(&'static str, Option<Object>)>> = BTreeMap::new();
    for (p, list) in &kids {
        let pid = id_of(*p);
        let e = edits.entry(pid).or_default();
        e.push(("First", Some(Object::Reference(items[list[0]].0))));
        e.push((
            "Last",
            Some(Object::Reference(items[list[list.len() - 1]].0)),
        ));
        let count = list.len() as i64;
        e.push((
            "Count",
            Some(Object::Integer(if p.is_some() { -count } else { count })),
        ));
        for (j, &i) in list.iter().enumerate() {
            let e = edits.entry(items[i].0).or_default();
            e.push(("Parent", Some(Object::Reference(pid))));
            e.push((
                "Prev",
                (j > 0).then(|| Object::Reference(items[list[j - 1]].0)),
            ));
            e.push((
                "Next",
                list.get(j + 1).map(|&n| Object::Reference(items[n].0)),
            ));
        }
    }
    for (i, (id, _)) in items.iter().enumerate() {
        if !kids.contains_key(&Some(i)) {
            let e = edits.entry(*id).or_default();
            e.push(("First", None));
            e.push(("Last", None));
            e.push(("Count", None));
        }
    }
    for (id, list) in edits {
        let d = doc.get_dictionary_mut(id).map_err(fail)?;
        for (key, value) in list {
            match value {
                Some(v) => d.set(key, v),
                None => {
                    d.remove(key.as_bytes());
                }
            }
        }
    }
    Ok(Some(root))
}

/// Where a link to a place in another file goes.
struct Goal {
    page: ObjectId,
    /// Points from the page's left and top.
    x: f64,
    y: f64,
    /// What the link is called.
    alt: String,
}

/// The height of a page that does not say its own, in points.
const A4_HEIGHT: f64 = 842.0;

fn page_height(doc: &Document, page: ObjectId) -> Option<f64> {
    let mb = doc.get_dictionary(page).ok()?.get(b"MediaBox").ok()?;
    let mb = doc.dereference(mb).ok()?.1.as_array().ok()?;
    let num = |o: &Object| {
        o.as_float()
            .ok()
            .map(f64::from)
            .or_else(|| o.as_i64().ok().map(|i| i as f64))
    };
    Some(num(mb.get(3)?)? - num(mb.get(1)?)?)
}

/// A place on a page, as a link has it.
fn place(page: ObjectId, x: Object, y: Object) -> Object {
    Object::Array(vec![
        Object::Reference(page),
        Object::Name(b"XYZ".to_vec()),
        x,
        y,
        Object::Integer(0),
    ])
}

/// Turns `dgd-goto:<id>` links into links to the page and place of `goals`.
fn resolve_links(doc: &mut Document, goals: &HashMap<Vec<u8>, Goal>) {
    let heights: HashMap<ObjectId, f64> = goals
        .values()
        .filter_map(|g| Some((g.page, page_height(doc, g.page)?)))
        .collect();
    let goto_id = |o: &Object| -> Option<Vec<u8>> {
        let s = o.as_str().ok()?;
        s.strip_prefix(GOTO).map(<[u8]>::to_vec)
    };
    for object in doc.objects.values_mut() {
        let Object::Dictionary(d) = object else {
            continue;
        };
        let link_id = d
            .get(b"A")
            .ok()
            .and_then(|a| a.as_dict().ok())
            .and_then(|a| a.get(b"URI").ok())
            .and_then(goto_id);
        if let Some(id) = link_id {
            match goals.get(&id) {
                Some(goal) => {
                    let h = heights.get(&goal.page).copied().unwrap_or(A4_HEIGHT);
                    d.remove(b"A");
                    // 10pt above the block, as Typst places its own links.
                    let y = h - (goal.y - 10.0).max(0.0);
                    d.set(
                        "Dest",
                        place(goal.page, Object::Real(goal.x), Object::Real(y)),
                    );
                    d.set("Contents", words(&goal.alt));
                }
                None => {
                    // Its target was not laid out: keep the text, drop the link.
                    d.remove(b"A");
                    d.set("Contents", Object::string_literal("Link"));
                }
            }
        }
        if let Some(id) = d.get(b"Alt").ok().and_then(goto_id) {
            let alt = goals.get(&id).map_or("Link", |g| &g.alt);
            d.set("Alt", words(alt));
        }
    }
}
