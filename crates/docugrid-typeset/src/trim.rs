//! Crop marks for a print shop (Phase WP).
//!
//! The print shop preset lays each page out with a bleed round it
//! (`docugrid_media::BLEED_MM`), so Typst gives the page a `/TrimBox` where
//! the paper is cut. This pass makes the page larger still and draws the
//! usual two short lines at each corner, outside the bleed, that show the
//! cutter where. They are `/Artifact` content on no PDF layer: not read
//! aloud, not copied, and never switched off.

use lopdf::{Dictionary, Object, ObjectId, Stream};

use crate::marks::{PT_PER_MM, append, media_box, numbers};

/// Length of each line, in millimetres.
pub const MARK_LENGTH_MM: f32 = 5.0;
/// Room left between the lines and the edge of the sheet, in millimetres.
const EDGE_MM: f32 = 1.0;
/// Thickness of the lines, in points.
const LINE_PT: f32 = 0.25;

/// Adds crop marks to every page of `doc` that has a `/TrimBox`. A PDF for
/// office printing or the screen has none and stays as it is.
///
/// # Errors
/// A message when a page's boxes or content cannot be read.
pub fn add_crop_marks(doc: &mut lopdf::Document) -> Result<(), String> {
    let mut open = None;
    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    for page in pages {
        let Ok(trim) = doc.get_dictionary(page).and_then(|d| d.get(b"TrimBox")) else {
            continue;
        };
        let [tx0, ty0, tx1, ty1] = numbers(doc, trim)?;
        let bleed = media_box(doc, page)?;
        let length = MARK_LENGTH_MM * PT_PER_MM;
        let mut ops = format!("Q\n/Artifact BMC\nq\n{LINE_PT} w\n0 0 0 RG\n");
        let mut line = |x0: f32, y0: f32, x1: f32, y1: f32| {
            ops.push_str(&format!("{x0:.3} {y0:.3} m\n{x1:.3} {y1:.3} l\n"));
        };
        for y in [ty0, ty1] {
            line(bleed[0] - length, y, bleed[0], y);
            line(bleed[2], y, bleed[2] + length, y);
        }
        for x in [tx0, tx1] {
            line(x, bleed[1] - length, x, bleed[1]);
            line(x, bleed[3], x, bleed[3] + length);
        }
        ops.push_str("S\nQ\nEMC\n");
        let open = *open
            .get_or_insert_with(|| doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec())));
        append(doc, page, open, ops)?;
        let room = length + EDGE_MM * PT_PER_MM;
        let sheet = [
            bleed[0] - room,
            bleed[1] - room,
            bleed[2] + room,
            bleed[3] + room,
        ];
        let dict = doc.get_dictionary_mut(page).map_err(|e| e.to_string())?;
        dict.set("BleedBox", page_box(bleed));
        dict.set("MediaBox", page_box(sheet));
    }
    Ok(())
}

fn page_box(numbers: [f32; 4]) -> Object {
    Object::Array(
        numbers
            .into_iter()
            .map(|v| Object::Real(v.into()))
            .collect(),
    )
}
