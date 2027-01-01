//! A picture file with its pixels as they came, and nothing else of it: no
//! camera data, place, preview or comment (Phase 17).
//!
//! It is used where the picture is kept at full size, and where packing it
//! again would make it larger or hardly smaller.

use crate::import::header_dimensions;

/// A JPEG without all that isn't the picture; its pixels aren't touched.
/// `None` for one that has to be packed again: cut short, or of a kind that
/// not every reader of a PDF shows (four inks, more than 8 bits a colour).
pub(crate) fn bare_jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![0xFF, 0xD8];
    let mut at = 2;
    if !bytes.starts_with(&out) {
        return None;
    }
    loop {
        if *bytes.get(at)? != 0xFF {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        match marker {
            // A filler before the marker.
            0xFF => {
                at += 1;
                continue;
            }
            // The end. Phones put more pictures and a film after it.
            0xD9 => {
                out.extend([0xFF, 0xD9]);
                break;
            }
            0x01 | 0xD0..=0xD8 => return None,
            _ => {}
        }
        let len = usize::from(u16::from_be_bytes([
            *bytes.get(at + 2)?,
            *bytes.get(at + 3)?,
        ]));
        let segment = bytes.get(at..at + 2 + len)?;
        at += 2 + len;
        match marker {
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                // Bits a colour, height, width, colours.
                if *segment.get(4)? != 8 || !matches!(segment.get(9)?, 1 | 3) {
                    return None;
                }
            }
            // The Adobe mark says how the colours are written: it stays.
            0xEE if segment.get(4..9) == Some(b"Adobe") => {}
            0xE0..=0xEF | 0xFE => continue,
            _ => {}
        }
        out.extend_from_slice(segment);
        if marker == 0xDA {
            let end = end_of_scan(bytes, at)?;
            out.extend_from_slice(&bytes[at..end]);
            at = end;
        }
    }
    header_dimensions(&out).is_some().then_some(out)
}

/// Where the next marker is after the packed pixels from `at`.
fn end_of_scan(bytes: &[u8], mut at: usize) -> Option<usize> {
    loop {
        at += bytes.get(at..)?.iter().position(|b| *b == 0xFF)?;
        match *bytes.get(at + 1)? {
            // A 255 among the pixels, or a restart mark.
            0x00 | 0xD0..=0xD7 => at += 2,
            _ => return Some(at),
        }
    }
}

/// A PNG without all that isn't the picture, packed as well as it can be;
/// its pixels aren't touched. `None` for a moving one, or one that can't be.
pub(crate) fn bare_png(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.windows(4).any(|w| w == b"acTL") {
        return None;
    }
    oxipng::optimize_from_memory(bytes, &crate::import::png_options()).ok()
}
