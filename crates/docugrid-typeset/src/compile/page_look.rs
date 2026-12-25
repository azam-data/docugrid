//! What a page draws behind its text (Phase WP): the background, the
//! watermark, the lines between page columns and the page border.
//!
//! Typst sizes a page's `background` with the bleed round it, so what fills
//! the page (colour, picture, band) goes to the edge of the bleed by itself;
//! what is measured from the paper's edge is moved in by [`Ctx::on_paper`].

use docugrid_ast::Section;
use docugrid_media::{Format, Prepared, picture_size};
use typst::utils::hash128;

use super::{
    CompileError, Ctx, ExportPreset, MasterPage, column_gap_centres_mm, lit, num, rgb, text,
};
use crate::figcache::CachedFile;
use crate::theme::{Edge, LineStyle, PageBackground, PageBorder, Watermark};

/// A picture for behind the text, `shown_mm` wide and faded to `percent`.
/// A photo is mixed with the colour behind it (`over`) where that is known;
/// other pictures can be seen through. An SVG stays one only at full
/// strength and with `keep_svg`.
///
/// # Errors
/// A message when the picture cannot be read.
pub fn faded_picture(
    bytes: &[u8],
    shown_mm: f64,
    percent: u8,
    over: Option<&str>,
    preset: ExportPreset,
    keep_svg: bool,
) -> Result<Prepared, String> {
    let mut picture = docugrid_media::prepare_for_export(bytes, shown_mm, None, preset)
        .map_err(|e| e.to_string())?;
    if picture.format == Format::Svg {
        picture.bytes = crate::outline::outline_text(&picture.bytes)?;
        if percent >= 100 && keep_svg {
            return Ok(picture);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let px = (shown_mm / 25.4 * preset.dpi()).round().max(1.0) as u32;
        let (bytes, width, height) = crate::outline::draw_svg(&picture.bytes, px)?;
        picture = Prepared {
            bytes,
            format: Format::Png,
            width,
            height,
        };
    }
    docugrid_media::fade(picture, percent, over.and_then(channels), preset)
        .map_err(|e| e.to_string())
}

/// Red, green and blue of a `#RRGGBB` colour.
fn channels(color: &str) -> Option<[u8; 3]> {
    let at = |i: usize| u8::from_str_radix(color.get(i..i + 2)?, 16).ok();
    Some([at(1)?, at(3)?, at(5)?])
}

/// The width that a picture of `size` is drawn at to cover a page of
/// `page` millimetres.
#[must_use]
pub fn cover_width_mm(page: (f64, f64), size: (u32, u32)) -> f64 {
    let aspect = f64::from(size.0.max(1)) / f64::from(size.1.max(1));
    page.0.max(page.1 * aspect)
}

/// Marks `content` as decoration on the layer of the Master Pages.
fn artifact(content: &str) -> String {
    format!("pdf.artifact(kind: \"watermark\", {content})")
}

/// `odd` on odd pages of the report and `even` on even ones.
fn by_side(odd: &str, even: &str) -> String {
    if odd == even {
        return odd.to_owned();
    }
    format!("context {{ if calc.even(here().page() + dg-before) {{ {even} }} else {{ {odd} }} }}")
}

impl Ctx<'_> {
    /// The `background` of `section`'s pages.
    pub(super) fn page_look(
        &mut self,
        mp: &MasterPage,
        section: &Section,
    ) -> Result<String, CompileError> {
        let mut parts = Vec::new();
        self.background(&mp.background, mp, &mut parts)?;
        if let Some(w) = &mp.watermark {
            parts.push(self.watermark(w, mp)?);
        }
        if let Some(rules) = column_rules(mp, section) {
            parts.push(self.on_paper(&rules));
        }
        if let Some(b) = &mp.border {
            parts.push(self.on_paper(&border(b, mp)));
        }
        Ok(match parts.as_slice() {
            [] => "none".into(),
            [one] => one.clone(),
            many => {
                let all: String = many.iter().map(|p| format!("#{p}")).collect();
                format!("[{all}]")
            }
        })
    }

    /// `content`, laid out in the paper's edges, in the page with its bleed.
    fn on_paper(&self, content: &str) -> String {
        let bleed = self.input.preset.bleed_mm();
        if bleed == 0.0 {
            return content.to_owned();
        }
        format!(
            "place(top + left, dx: {b}mm, dy: {b}mm, block(width: 100% - {d}mm, height: 100% - {d}mm, {content}))",
            b = num(bleed),
            d = num(2.0 * bleed)
        )
    }

    fn background(
        &mut self,
        bg: &PageBackground,
        mp: &MasterPage,
        parts: &mut Vec<String>,
    ) -> Result<(), CompileError> {
        if let Some(color) = &bg.color {
            parts.push(artifact(&format!(
                "place(top + left, rect(width: 100%, height: 100%, fill: {}))",
                rgb(color)
            )));
        }
        if let Some(p) = &bg.picture {
            let page = mp.page_size_mm();
            let over = bg.color.as_deref().unwrap_or("#FFFFFF");
            let shown = |size| cover_width_mm(page, size);
            let picture = (p.asset.as_str(), p.opacity_percent, Some(over));
            if let Some((path, _)) = self.look_picture(picture, shown)? {
                parts.push(artifact(&format!(
                    "place(top + left, image({}, width: 100%, height: 100%, fit: \"cover\"))",
                    lit(&path)
                )));
            }
        }
        if let Some(band) = &bg.band {
            let across = format!("{}mm", num(band.width_mm + self.input.preset.bleed_mm()));
            let at = |edge: Edge| {
                let (w, h) = match edge {
                    Edge::Top | Edge::Bottom => ("100%", across.as_str()),
                    Edge::Left | Edge::Right => (across.as_str(), "100%"),
                };
                format!(
                    "place({}, rect(width: {w}, height: {h}, fill: {}))",
                    name(edge),
                    rgb(&band.color)
                )
            };
            let odd = mp.odd_edge(band.edge);
            let even = if mp.mirror_margins { odd.facing() } else { odd };
            parts.push(artifact(&by_side(&at(odd), &at(even))));
        }
        Ok(())
    }

    fn watermark(&mut self, w: &Watermark, mp: &MasterPage) -> Result<String, CompileError> {
        let body = match &w.picture {
            Some(p) => {
                let width = mp.page_size_mm().0 * f64::from(p.width_percent) / 100.0;
                let picture = (p.asset.as_str(), w.opacity_percent, None);
                match self.look_picture(picture, |_| width)? {
                    Some((path, width)) => {
                        format!("image({}, width: {}mm)", lit(&path), num(width))
                    }
                    None => "[]".into(),
                }
            }
            None => format!(
                "text(size: {}pt, weight: \"bold\", fill: {}.transparentize({}%))[{}]",
                w.size_pt,
                rgb(&w.color),
                100u8.saturating_sub(w.opacity_percent.min(100)),
                text(&w.text)
            ),
        };
        Ok(artifact(&format!(
            "place(center + horizon, rotate({}deg, {body}))",
            w.turn()
        )))
    }

    /// The file of a picture behind the text and the width it is shown at;
    /// `None` when the report does not have it. `picture` is the stored
    /// picture, its strength and the colour behind it; `shown` gives the
    /// width in millimetres for the picture's own size.
    fn look_picture(
        &mut self,
        (asset, percent, over): (&str, u8, Option<&str>),
        shown: impl FnOnce((u32, u32)) -> f64,
    ) -> Result<Option<(String, f64)>, CompileError> {
        let Some(bytes) = self.input.assets.get(asset) else {
            self.broken.insert(format!("image {asset}"));
            return Ok(None);
        };
        let width = shown(picture_size(bytes).unwrap_or((1, 1)));
        let preset = self.input.preset;
        let key = hash128(&(
            "look",
            asset,
            width.to_bits(),
            percent,
            over,
            format!("{preset:?}"),
        ));
        let CachedFile { name, bytes } = self.figure_file(key, || {
            let made =
                faded_picture(bytes, width, percent, over, preset, true).map_err(|error| {
                    CompileError::Image {
                        asset: asset.to_string(),
                        error,
                    }
                })?;
            let name = docugrid_media::asset_name(&made.bytes, made.format);
            Ok(CachedFile {
                name,
                bytes: made.bytes,
            })
        })?;
        let path = format!("assets/{name}");
        self.files.entry(path.clone()).or_insert(bytes);
        Ok(Some((path, width)))
    }
}

/// The lines between `section`'s page columns, when it has them.
fn column_rules(mp: &MasterPage, section: &Section) -> Option<String> {
    let c = section.columns.filter(|c| c.line && c.count > 1)?;
    let m = mp.page_margins();
    let (_, height) = mp.page_size_mm();
    let xs = column_gap_centres_mm(mp, c.count, f64::from(c.gap_mm))
        .iter()
        .map(|x| format!("{}mm", num(*x)))
        .collect::<Vec<_>>();
    Some(format!(
        "pdf.artifact(kind: \"other\", dg-col-rules({}, ({},), {}mm, {}mm, {}mm))",
        lit(section.id.as_str()),
        xs.join(", "),
        num(m.top),
        num(height - m.bottom),
        num(mp.even_page_margins().left - m.left)
    ))
}

/// The line round the page.
fn border(b: &PageBorder, mp: &MasterPage) -> String {
    let dash = match b.style {
        LineStyle::Solid | LineStyle::Double => "solid",
        LineStyle::Dashed => "dashed",
        LineStyle::Dotted => "dotted",
    };
    let line = format!(
        "(paint: {}, thickness: {}pt, dash: \"{dash}\")",
        rgb(&b.color),
        num(b.width_pt)
    );
    // `flip`: the edges of an even page of mirrored ones.
    let drawn = |flip: bool| {
        let side = |edge: Edge| if flip { edge.facing() } else { edge };
        let edges: Vec<Edge> = b.edges.iter().map(|e| side(mp.odd_edge(*e))).collect();
        let stroke = Edge::ALL.map(|e| {
            let shown = if edges.contains(&e) { &line } else { "none" };
            format!("{}: {shown}", name(e))
        });
        let frame = |further_pt: f64| {
            let pad = Edge::ALL.map(|e| {
                // An edge without a line: the others run to the paper's edge.
                let inset = if edges.contains(&e) {
                    let mm = num(b.inset_mm(mp, side(e)));
                    format!("{mm}mm + {}pt", num(b.width_pt / 2.0 + further_pt))
                } else {
                    "0mm".into()
                };
                format!("{}: {inset}", name(e))
            });
            format!(
                "place(top + left, pad({}, rect(width: 100%, height: 100%, stroke: ({}))))",
                pad.join(", "),
                stroke.join(", ")
            )
        };
        if b.style == LineStyle::Double {
            format!("[#{}#{}]", frame(0.0), frame(2.0 * b.width_pt))
        } else {
            frame(0.0)
        }
    };
    artifact(&by_side(&drawn(false), &drawn(mp.mirror_margins)))
}

/// Typst's name for an edge.
fn name(edge: Edge) -> &'static str {
    match edge {
        Edge::Top => "top",
        Edge::Bottom => "bottom",
        Edge::Left => "left",
        Edge::Right => "right",
    }
}
