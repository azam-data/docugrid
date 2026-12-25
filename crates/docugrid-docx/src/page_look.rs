//! What a page draws behind its text, in the Word copy (Phase WP). Word has
//! page borders of its own (`w:pgBorders`). A watermark, a page colour, a
//! picture and a band are shapes in the page's header that stand behind the
//! text, as Word's own watermark is: it can be removed there with Design >
//! Watermark.

use std::fmt::Write as _;

use docugrid_media::picture_size;
use docugrid_typeset::theme::{Edge, LineStyle, MasterPage, PageBorder, Watermark};
use docugrid_typeset::{cover_width_mm, faded_picture};

use super::{REL_IMAGE, Writer, esc, hex};

/// Points in a millimetre.
const PT_PER_MM: f64 = 72.0 / 25.4;
/// The furthest that Word can put a page border, in points.
const MAX_BORDER_SPACE_PT: f64 = 31.0;
/// The width of a letter and the height of a line of a watermark's words, in
/// sizes: Word stretches the words to their box, so it needs a good guess.
const LETTER_EM: f64 = 0.66;
const LINE_EM: f64 = 1.17;

/// The page that shapes behind the text are for.
#[derive(Debug, Clone, Copy)]
pub(super) struct Behind {
    /// Width and height in millimetres, as the page is turned.
    pub size: (f64, f64),
    /// An even page of facing ones.
    pub even: bool,
}

/// Where a shape is: from the page's top left corner in points, or in the
/// middle of the page and turned by some degrees.
enum Place {
    At(f64, f64),
    Middle(i16),
}

/// Whether `mp` has something to draw in its headers.
pub(super) fn has_shapes(mp: &MasterPage) -> bool {
    !mp.background.is_none() || mp.watermark.is_some()
}

impl Writer<'_> {
    /// The shapes behind the text of `mp`'s pages, as runs of a header.
    pub(super) fn shapes(&mut self, mp: &MasterPage, page: Behind) -> String {
        let (w, h) = (page.size.0 * PT_PER_MM, page.size.1 * PT_PER_MM);
        let mut out = String::new();
        let bg = &mp.background;
        if let Some(color) = &bg.color {
            out.push_str(&self.filled((0.0, 0.0), (w, h), color));
        }
        if let Some(p) = &bg.picture {
            let over = bg.color.as_deref().unwrap_or("#FFFFFF");
            let shown = |size| cover_width_mm(page.size, size);
            let picture = (p.asset.as_str(), p.opacity_percent, Some(over));
            if let Some((rel, aspect)) = self.look_picture(picture, shown) {
                out.push_str(&self.picture_shape(
                    &rel,
                    &Place::At(0.0, 0.0),
                    (w, h),
                    &cover_crop(h / w, aspect),
                ));
            }
        }
        if let Some(band) = &bg.band {
            let odd = mp.odd_edge(band.edge);
            let edge = if page.even && mp.mirror_margins {
                odd.facing()
            } else {
                odd
            };
            let b = band.width_mm * PT_PER_MM;
            let (at, size) = match edge {
                Edge::Top => ((0.0, 0.0), (w, b)),
                Edge::Bottom => ((0.0, h - b), (w, b)),
                Edge::Left => ((0.0, 0.0), (b, h)),
                Edge::Right => ((w - b, 0.0), (b, h)),
            };
            out.push_str(&self.filled(at, size, &band.color));
        }
        if let Some(mark) = &mp.watermark {
            out.push_str(&self.watermark(mark, page.size));
        }
        out
    }

    fn watermark(&mut self, mark: &Watermark, page: (f64, f64)) -> String {
        let place = Place::Middle(mark.turn());
        if let Some(p) = &mark.picture {
            let width = page.0 * f64::from(p.width_percent) / 100.0;
            let picture = (p.asset.as_str(), mark.opacity_percent, None);
            let Some((rel, aspect)) = self.look_picture(picture, |_| width) else {
                return String::new();
            };
            let size = (width * PT_PER_MM, width * PT_PER_MM * aspect);
            return self.picture_shape(&rel, &place, size, "");
        }
        let words = mark.text.trim();
        let size = f64::from(mark.size_pt);
        #[allow(clippy::cast_precision_loss)]
        let wide = words.chars().count() as f64 * size * LETTER_EM;
        // Words too long for the page are made smaller, not cut off.
        let fit = (page.0.hypot(page.1) * PT_PER_MM * 0.9 / wide).min(1.0);
        let n = self.next_shape();
        let style = shape_style(&place, (wide * fit, size * LINE_EM * fit), n);
        format!(
            "<w:r><w:pict><v:shapetype id=\"_x0000_t136\" coordsize=\"21600,21600\" o:spt=\"136\" adj=\"10800\" path=\"m@7,l@8,m@5,21600l@6,21600e\"><v:formulas><v:f eqn=\"sum #0 0 10800\"/><v:f eqn=\"prod #0 2 1\"/><v:f eqn=\"sum 21600 0 @1\"/><v:f eqn=\"sum 0 0 @2\"/><v:f eqn=\"sum 21600 0 @3\"/><v:f eqn=\"if @0 @3 0\"/><v:f eqn=\"if @0 21600 @1\"/><v:f eqn=\"if @0 0 @2\"/><v:f eqn=\"if @0 @4 21600\"/></v:formulas><v:path textpathok=\"t\" o:connecttype=\"rect\"/><v:textpath on=\"t\" fitshape=\"t\"/></v:shapetype><v:shape id=\"PowerPlusWaterMarkObject{n}\" type=\"#_x0000_t136\" style=\"{style}\" o:allowincell=\"f\" fillcolor=\"#{}\" stroked=\"f\"><v:fill opacity=\"{:.2}\"/><v:textpath style=\"font-family:&quot;Noto Sans&quot;;font-size:1pt;font-weight:bold\" string=\"{}\"/></v:shape></w:pict></w:r>",
            hex(&mark.color),
            f64::from(mark.opacity_percent) / 100.0,
            esc(words)
        )
    }

    /// A rectangle of one colour.
    fn filled(&mut self, at: (f64, f64), size: (f64, f64), color: &str) -> String {
        let n = self.next_shape();
        let style = shape_style(&Place::At(at.0, at.1), size, n);
        format!(
            "<w:r><w:pict><v:rect id=\"DocuGridPage{n}\" style=\"{style}\" o:allowincell=\"f\" fillcolor=\"#{}\" stroked=\"f\"/></w:pict></w:r>",
            hex(color)
        )
    }

    fn picture_shape(&mut self, rel: &str, place: &Place, size: (f64, f64), crop: &str) -> String {
        let n = self.next_shape();
        let style = shape_style(place, size, n);
        format!(
            "<w:r><w:pict><v:rect id=\"DocuGridPage{n}\" style=\"{style}\" o:allowincell=\"f\" filled=\"f\" stroked=\"f\"><v:imagedata r:id=\"{rel}\" o:title=\"\"{crop}/></v:rect></w:pict></w:r>"
        )
    }

    fn next_shape(&mut self) -> u32 {
        self.drawing_id += 1;
        self.drawing_id
    }

    /// A picture behind the text, as the PDF makes it: the reference to its
    /// file from the header being written, and its height by its width.
    fn look_picture(
        &mut self,
        (asset, percent, over): (&str, u8, Option<&str>),
        shown: impl FnOnce((u32, u32)) -> f64,
    ) -> Option<(String, f64)> {
        let Some(bytes) = self.input.assets.get(asset) else {
            self.broken.insert(format!("image {asset}"));
            return None;
        };
        let size = picture_size(bytes).unwrap_or((1, 1));
        let aspect = f64::from(size.1.max(1)) / f64::from(size.0.max(1));
        let width = shown(size);
        let key = format!("{asset}/{width}/{percent}/{over:?}");
        if let Some(file) = self.look_files.get(&key).cloned() {
            return Some((self.rel(REL_IMAGE, file, false), aspect));
        }
        let preset = self.input.preset;
        match faded_picture(bytes, width, percent, over, preset, false) {
            Ok(made) => {
                let rel = self.add_media(made.format.ext(), made.bytes);
                let file = self.rels.last().map(|r| r.target.clone());
                self.look_files.insert(key, file.unwrap_or_default());
                Some((rel, aspect))
            }
            Err(e) => {
                self.broken.insert(format!("image {asset}: {e}"));
                None
            }
        }
    }

    /// Word's page border for `mp`; empty without one.
    pub(super) fn page_borders(&mut self, mp: &MasterPage) -> String {
        let Some(b) = &mp.border else {
            return String::new();
        };
        let margins = mp.page_margins();
        let edges: Vec<Edge> = b.edges.iter().map(|e| mp.odd_edge(*e)).collect();
        // Word measures from the paper's edge or from the text, and no
        // further than 31 points either way.
        let from_edge = |e: Edge| b.inset_mm(mp, e) * PT_PER_MM;
        let from_text =
            |e: Edge| ((margins.at(e) - b.inset_mm(mp, e)) * PT_PER_MM - b.width_pt).max(0.0);
        let fits = |space: &dyn Fn(Edge) -> f64| {
            edges.iter().all(|e| space(*e) <= MAX_BORDER_SPACE_PT + 0.5)
        };
        let text = !fits(&from_edge) && fits(&from_text);
        if !text && !fits(&from_edge) {
            self.warn("the page border is nearer the paper's edge in the Word copy: Word can put it no further in than 11 mm");
        }
        if mp.look_faces() {
            self.warn("Word draws the page border the same on odd and even pages");
        }
        let mut s = format!(
            "<w:pgBorders w:offsetFrom=\"{}\">",
            if text { "text" } else { "page" }
        );
        for (edge, name) in [
            (Edge::Top, "top"),
            (Edge::Left, "left"),
            (Edge::Bottom, "bottom"),
            (Edge::Right, "right"),
        ] {
            if edges.contains(&edge) {
                let space = if text {
                    from_text(edge)
                } else {
                    from_edge(edge)
                };
                let _ = write!(s, "<w:{name} {}/>", border_line(b, space));
            }
        }
        s.push_str("</w:pgBorders>");
        s
    }
}

fn border_line(b: &PageBorder, space_pt: f64) -> String {
    let style = match b.style {
        LineStyle::Solid => "single",
        LineStyle::Dashed => "dashed",
        LineStyle::Dotted => "dotted",
        LineStyle::Double => "double",
    };
    format!(
        "w:val=\"{style}\" w:sz=\"{:.0}\" w:space=\"{:.0}\" w:color=\"{}\"",
        (b.width_pt * 8.0).clamp(2.0, 96.0),
        space_pt.clamp(0.0, MAX_BORDER_SPACE_PT),
        hex(&b.color)
    )
}

/// The CSS of a shape behind the text; later shapes are drawn over earlier
/// ones.
fn shape_style(place: &Place, (w, h): (f64, f64), n: u32) -> String {
    let at = match place {
        Place::At(x, y) => format!(
            "margin-left:{x:.2}pt;margin-top:{y:.2}pt;mso-position-horizontal-relative:page;mso-position-vertical-relative:page"
        ),
        Place::Middle(turn) => format!(
            "margin-left:0;margin-top:0;rotation:{};mso-position-horizontal:center;mso-position-horizontal-relative:page;mso-position-vertical:center;mso-position-vertical-relative:page",
            turn.rem_euclid(360)
        ),
    };
    format!(
        "position:absolute;width:{w:.2}pt;height:{h:.2}pt;z-index:{};{at}",
        -251_600_000 + i64::from(n)
    )
}

/// What to cut off a picture `aspect` high by its width so that it covers a
/// page `page` high by its width.
fn cover_crop(page: f64, aspect: f64) -> String {
    if (page - aspect).abs() < 0.001 {
        String::new()
    } else if aspect > page {
        let cut = (1.0 - page / aspect) / 2.0;
        format!(" croptop=\"{cut:.4}\" cropbottom=\"{cut:.4}\"")
    } else {
        let cut = (1.0 - aspect / page) / 2.0;
        format!(" cropleft=\"{cut:.4}\" cropright=\"{cut:.4}\"")
    }
}
