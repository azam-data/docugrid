//! How large a picture of the report is shown: cropped, with its border and
//! turned (Phase 14). The PDF and the Word copy both ask [`PictureBox::of`].

use docugrid_ast::{BlockContent, FrameLine, TENTHS_PER_MM};
use docugrid_media::Format;

/// How much of the page's text height a turned picture may take, so its
/// caption still fits under it.
const TALLEST: f64 = 0.9;

/// A picture's sizes on the page, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureBox {
    /// The cropped picture itself, before it is turned and without its border.
    pub width: f64,
    pub height: f64,
    /// Thickness of its border; 0 for none.
    pub border: f64,
    /// What it takes up on the page, turned and with its border.
    pub box_width: f64,
    pub box_height: f64,
}

/// The room a picture is shown in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// The text's width in mm.
    pub width: f64,
    /// The text's height in mm; `None` in a frame, which the picture fills
    /// as wide as it is once turned.
    pub height: Option<f64>,
}

impl PictureBox {
    /// The sizes of the picture block `content`, stored as `bytes`; `None`
    /// for any other block. With its border it is as wide as its `width`
    /// says, but turned no wider or higher than `room`.
    #[must_use]
    pub fn of(content: &BlockContent, bytes: &[u8], room: Room) -> Option<Self> {
        let BlockContent::Image {
            crop,
            rotate,
            border,
            width,
            ..
        } = content
        else {
            return None;
        };
        let (kept_w, kept_h) = crop.as_ref().map_or((1.0, 1.0), docugrid_ast::Crop::kept);
        let natural = natural_width_mm(bytes).map(|w| w * kept_w);
        let wanted = docugrid_ast::image_width_mm(*width, natural, room.width);
        let ratio = docugrid_media::picture_size(bytes)
            .filter(|(w, h)| *w > 0 && *h > 0)
            .map_or(1.0, |(w, h)| {
                f64::from(h) * kept_h / (f64::from(w) * kept_w)
            });
        // Never so thick that little of the picture is left.
        let border = border.as_ref().map_or(0.0, thickness).min(wanted / 4.0);
        let (sin, cos) = f64::from(*rotate).to_radians().sin_cos();
        let (sin, cos) = (sin.abs(), cos.abs());
        // How wide the picture is when what it takes up, turned, is `size`
        // wide (or high, with `sin` and `cos` changed about).
        let filling =
            |size: f64, cos: f64, sin: f64| (size - border * (cos + sin)) / (cos + ratio * sin);
        let across = filling(room.width, cos, sin);
        let mut own = wanted - border;
        if *rotate != 0 {
            own = match room.height {
                Some(high) => own.min(across).min(filling(high * TALLEST, sin, cos)),
                None => filling(wanted, cos, sin),
            }
            .max(1.0);
        }
        let height = own * ratio;
        let (w, h) = (own + border, height + border);
        Some(Self {
            width: own,
            height,
            border,
            box_width: w * cos + h * sin,
            box_height: w * sin + h * cos,
        })
    }
}

/// A line's thickness in mm.
#[must_use]
pub fn thickness(line: &FrameLine) -> f64 {
    f64::from(line.width) / TENTHS_PER_MM
}

/// Natural width: SVG at 96 px per inch, PNG at 150 DPI; `None` for a photo,
/// which fills its column.
fn natural_width_mm(bytes: &[u8]) -> Option<f64> {
    match Format::sniff(bytes)? {
        Format::Svg => {
            let svg = std::str::from_utf8(bytes).ok()?;
            let doc = roxml_width(svg)?;
            Some(doc * 25.4 / 96.0)
        }
        Format::Png => {
            let w = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
            Some(f64::from(w) * 25.4 / 150.0)
        }
        Format::Jpeg => None,
    }
}

fn roxml_width(svg: &str) -> Option<f64> {
    // The sanitized SVG root carries viewBox or width; read either cheaply.
    let start = svg.find("<svg")?;
    let tag_end = svg[start..].find('>')? + start;
    let tag = &svg[start..tag_end];
    if let Some(i) = tag.find("viewBox=\"") {
        let rest = &tag[i + 9..];
        let vb = &rest[..rest.find('"')?];
        let n: Vec<f64> = vb
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        if n.len() == 4 && n[2] > 0.0 {
            return Some(n[2]);
        }
    }
    let i = tag.find(" width=\"")?;
    let rest = &tag[i + 8..];
    rest[..rest.find('"')?].trim_end_matches("px").parse().ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    /// An SVG 300 by 150 px.
    const WIDE: &[u8] =
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 150" width="300" height="150"></svg>"#;
    const PAGE: Room = Room {
        width: 170.0,
        height: Some(240.0),
    };

    fn sized(look: serde_json::Value, room: Room) -> PictureBox {
        let mut v = json!({"type": "image", "asset": format!("{}.svg", "a".repeat(64)), "alt": ""});
        for (key, value) in look.as_object().unwrap() {
            v[key] = value.clone();
        }
        PictureBox::of(&serde_json::from_value(v).unwrap(), WIDE, room).unwrap()
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 0.01, "{a} vs {b}");
    }

    #[test]
    fn a_picture_keeps_its_size_when_it_is_turned() {
        let b = sized(json!({"width": 50}), PAGE);
        near(b.width, 85.0);
        near(b.box_height, 42.5);
        let b = sized(json!({"width": 50, "rotate": 90}), PAGE);
        near(b.width, 85.0);
        near(b.box_width, 42.5);
        near(b.box_height, 85.0);
        let b = sized(json!({"width": 50, "rotate": 30}), PAGE);
        near(b.box_width, 85.0 * 0.866_03 + 42.5 * 0.5);
    }

    #[test]
    fn turned_it_stays_in_its_room() {
        // Cropped to a tall strip, turned on its side.
        let crop = json!({"left": 400, "top": 0, "right": 400, "bottom": 0});
        let b = sized(json!({"width": 100, "crop": crop, "rotate": 270}), PAGE);
        near(b.box_width, 170.0);
        near(b.width, 170.0 / 2.5);
        let low = Room {
            width: 250.0,
            height: Some(100.0),
        };
        near(
            sized(json!({"width": 100, "rotate": 90}), low).box_height,
            90.0,
        );
    }

    #[test]
    fn in_a_frame_it_fills_the_width_turned_too() {
        let frame = Room {
            width: 60.0,
            height: None,
        };
        let line = json!({"color": "#112233", "width": 20});
        for rotate in [0, 45, 90, 200] {
            let b = sized(
                json!({"width": 100, "rotate": rotate, "border": line}),
                frame,
            );
            near(b.box_width, 60.0);
        }
    }

    #[test]
    fn a_border_is_within_the_width_and_a_crop_makes_its_own_size_less() {
        let b = sized(
            json!({"width": 50, "border": {"color": "#112233", "width": 10}}),
            PAGE,
        );
        near(b.width, 84.0);
        near(b.box_width, 85.0);
        near(b.box_height, 43.0);
        let crop = json!({"left": 0, "top": 0, "right": 500, "bottom": 0});
        near(sized(json!({}), PAGE).width, 300.0 * 25.4 / 96.0);
        near(
            sized(json!({ "crop": crop }), PAGE).width,
            150.0 * 25.4 / 96.0,
        );
    }
}
