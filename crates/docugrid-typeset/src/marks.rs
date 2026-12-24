//! Sign-back corner marks (blueprint §6 "Smart Sign-Back": "DocuGrid-exported
//! PDFs with 1 mm print-only corner micro-fiducials").
//!
//! Every page gets four solid 1 mm black squares, one near each corner,
//! centred [`MARK_INSET_MM`] from both edges. `signback-core` finds them on a
//! scan or photo of the printed, signed page and lines the scan up with the
//! exported PDF from their centres.
//!
//! PDF/A-2 does not allow content that only prints (it forbids the `/AS`
//! usage settings that would hide a layer on screen and show it on paper,
//! and annotations hidden on screen), so the marks are also visible on
//! screen. They are drawn as `/Artifact` content (not read aloud, not
//! copied) and on no PDF layer, so switching layers off before printing
//! never removes them.

use lopdf::{Dictionary, Object, ObjectId, Stream};

/// Side of each square mark, in millimetres.
pub const MARK_SIZE_MM: f32 = 1.0;
/// Distance from the page edges to each mark's centre, in millimetres.
/// Office printers leave about 4 to 5 mm unprinted at the edges.
pub const MARK_INSET_MM: f32 = 7.0;

pub(crate) const PT_PER_MM: f32 = 72.0 / 25.4;

/// Adds the four corner marks to every page of `doc`.
///
/// # Errors
/// A message when a page has no usable `/MediaBox`.
pub fn add(doc: &mut lopdf::Document) -> Result<(), String> {
    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let open = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
    for page in pages {
        let [x0, y0, x1, y1] = media_box(doc, page)?;
        let side = MARK_SIZE_MM * PT_PER_MM;
        let inset = MARK_INSET_MM * PT_PER_MM;
        let mut ops = String::from("Q\n/Artifact BMC\nq\n0 0 0 rg\n");
        for (cx, cy) in [
            (x0 + inset, y1 - inset),
            (x1 - inset, y1 - inset),
            (x0 + inset, y0 + inset),
            (x1 - inset, y0 + inset),
        ] {
            ops.push_str(&format!(
                "{:.3} {:.3} {side:.3} {side:.3} re\n",
                cx - side / 2.0,
                cy - side / 2.0
            ));
        }
        ops.push_str("f\nQ\nEMC\n");
        append(doc, page, open, ops)?;
    }
    Ok(())
}

/// Draws `ops` over page `page`. They start with a `Q` that takes back the
/// page's own graphics state, which `open` (a stream of one `q`) keeps.
pub(crate) fn append(
    doc: &mut lopdf::Document,
    page: ObjectId,
    open: ObjectId,
    ops: String,
) -> Result<(), String> {
    let marks = doc.add_object(Stream::new(Dictionary::new(), ops.into_bytes()));
    let dict = doc
        .get_dictionary_mut(page)
        .map_err(|e| format!("page {page:?}: {e}"))?;
    let mut contents = vec![Object::Reference(open)];
    match dict.get(b"Contents") {
        Ok(Object::Array(list)) => contents.extend(list.iter().cloned()),
        Ok(other @ Object::Reference(_)) => contents.push(other.clone()),
        _ => return Err(format!("page {page:?} has no content stream")),
    }
    contents.push(Object::Reference(marks));
    dict.set("Contents", Object::Array(contents));
    Ok(())
}

pub(crate) fn media_box(doc: &lopdf::Document, page: ObjectId) -> Result<[f32; 4], String> {
    let mut id = page;
    for _ in 0..32 {
        let dict = doc
            .get_dictionary(id)
            .map_err(|e| format!("page {page:?}: {e}"))?;
        if let Ok(b) = dict.get(b"MediaBox") {
            return numbers(doc, b).map_err(|e| format!("page {page:?}: MediaBox: {e}"));
        }
        id = dict
            .get(b"Parent")
            .and_then(Object::as_reference)
            .map_err(|_| format!("page {page:?} has no MediaBox"))?;
    }
    Err(format!("page {page:?}: page tree too deep"))
}

/// The four numbers of a page box.
pub(crate) fn numbers(doc: &lopdf::Document, list: &Object) -> Result<[f32; 4], String> {
    let (_, list) = doc.dereference(list).map_err(|e| e.to_string())?;
    let list = list.as_array().map_err(|e| e.to_string())?;
    let mut out = [0.0f32; 4];
    if list.len() != 4 {
        return Err("not four numbers".into());
    }
    for (o, v) in out.iter_mut().zip(list) {
        *o = v.as_float().map_err(|e| e.to_string())?;
    }
    Ok(out)
}
