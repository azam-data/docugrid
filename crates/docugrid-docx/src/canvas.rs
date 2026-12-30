//! Free-layout pages (Phases 14 and 15) in the Word copy.
//!
//! Each page has one paragraph of no height that all its frames are anchored
//! in, placed from the page's corner. They stand there in the order of the
//! PDF ([`docugrid_ast::DrawPlan`]): the reading order, which is also the
//! order whatever reads the file finds them in, with the later ones on top.
//!
//! * Text is a text box. Text that runs on through several frames is all in
//!   the first one's box, and the others are Word's own linked boxes.
//! * A picture or chart by itself, without a caption, is a picture placed on
//!   the page; the frame's colour and outline are a shape behind it.
//! * A drawn shape is Word's own, marked as decoration.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use docugrid_ast::{
    Block, BlockContent, BlockId, Canvas, Color, Frame, FrameContent, FrameId, FrameLine, Inline,
    Placement, Section, Shape as Drawing, TENTHS_PER_MM,
};
use docugrid_typeset::theme::{MasterPage, Running};
use docugrid_typeset::{PictureBox, Room};

use super::{CAPTION_MM, DocxError, Drawn, Writer, emu, graphic, hex};

/// Millimetres in a point.
const PT: f64 = 25.4 / 72.0;

/// `mp` as free-layout pages have it: only what stands behind the text.
pub(super) fn bare(mp: MasterPage) -> MasterPage {
    MasterPage {
        columns: 1,
        header: Running::default(),
        footer: Running::default(),
        first_page: None,
        even_pages: None,
        line_numbers: None,
        show_document_title: false,
        generated: Vec::new(),
        ..mp
    }
}

/// A box on the page, in mm from its corner.
#[derive(Debug, Clone, Copy)]
struct Spot {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Spot {
    fn of(frame: &Frame) -> Self {
        let [x, y, w, h] = frame.rect.mm();
        Self { x, y, w, h }
    }
}

/// What a text box holds.
enum Text<'a> {
    /// Its own text; `chain` is the number of the chain that it starts.
    Own { xml: &'a str, chain: Option<u16> },
    /// What the boxes before it in the chain have no room for.
    Linked { chain: u16, nth: usize },
}

impl Writer<'_> {
    /// The pages of a free-layout section.
    pub(super) fn canvas(
        &mut self,
        section: &Section,
        canvas: &Canvas,
        body: &mut String,
    ) -> Result<(), DocxError> {
        let position: BTreeMap<&str, usize> = section
            .blocks
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id.as_str(), i))
            .collect();
        let at = |b: &BlockId| position.get(b.as_str()).copied().unwrap_or(usize::MAX);
        // The numbers of the chains whose first box is written.
        let mut chains: BTreeMap<&FrameId, u16> = BTreeMap::new();
        for (n, page) in canvas.pages.iter().enumerate() {
            let mut shapes = String::new();
            for i in canvas.draw_plan(n, at).order {
                let frame = &page.frames[i];
                match &frame.content {
                    FrameContent::Shape { shape } => {
                        shapes.push_str(&self.drawing(frame, *shape));
                    }
                    FrameContent::Blocks { blocks } => {
                        let blocks: Vec<&Block> = blocks
                            .iter()
                            .filter_map(|b| section.blocks.get(at(b)))
                            .collect();
                        let chain = canvas.chain(frame);
                        if chain.len() > 1 {
                            self.chains += 1;
                            chains.insert(&frame.id, self.chains);
                        }
                        self.content_frame(&blocks, &chain, &mut shapes)?;
                    }
                    FrameContent::Linked { .. } => {
                        let (head, nth) = canvas.head(frame);
                        if let Some(&chain) = chains.get(&head.id) {
                            let text = Text::Linked { chain, nth };
                            shapes.push_str(&self.box_on_page(
                                frame,
                                Spot::of(frame),
                                &text,
                                false,
                            ));
                        }
                    }
                }
            }
            let turn = if n > 0 { "<w:pageBreakBefore/>" } else { "" };
            let _ = write!(
                body,
                "<w:p><w:pPr>{turn}<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/></w:pPr>{shapes}</w:p>"
            );
        }
        Ok(())
    }

    /// The frame that holds `blocks`, the first of its `chain`.
    fn content_frame(
        &mut self,
        blocks: &[&Block],
        chain: &[(usize, &Frame)],
        out: &mut String,
    ) -> Result<(), DocxError> {
        let Some(&(_, frame)) = chain.first() else {
            return Ok(());
        };
        let mm = |tenths: i32| f64::from(tenths) / TENTHS_PER_MM;
        // As the PDF sets a chain: as wide as its narrowest frame.
        let width = chain.iter().map(|(_, f)| f.inner().0).min().map_or(1.0, mm);
        let tallest = chain.iter().map(|(_, f)| f.inner().1).max().map_or(1.0, mm);
        let outside = std::mem::replace(&mut self.text_width_mm, width);
        self.frame_height_mm = Some(tallest);
        self.in_box = Some("a frame");
        let done = self.frame_content(blocks, chain, frame, out);
        self.in_box = None;
        self.frame_height_mm = None;
        self.text_width_mm = outside;
        done
    }

    fn frame_content(
        &mut self,
        blocks: &[&Block],
        chain: &[(usize, &Frame)],
        frame: &Frame,
        out: &mut String,
    ) -> Result<(), DocxError> {
        if let ([block], [_]) = (blocks, chain)
            && self.stands_alone(block)
        {
            return self.picture_on_page(block, frame, out);
        }
        let mut inner = String::new();
        let mut needed = 0.0;
        for (n, block) in blocks.iter().enumerate() {
            let mut block = (*block).clone();
            if n == 0 {
                // Text starts at the top of its frame.
                block.format.space_before_pt = Some(0);
            }
            self.tracked_block(&block, &mut inner)?;
            needed += self.block_height_mm(&block);
        }
        if !inner.ends_with("</w:p>") {
            // Word can't open a box without a paragraph at its end.
            inner.push_str("<w:p/>");
        }
        if chain.len() > 1 {
            let room: f64 = chain
                .iter()
                .map(|(_, f)| f64::from(f.inner().1) / TENTHS_PER_MM)
                .sum();
            if needed > room {
                self.warn("the text of linked frames may be longer than the frames in the Word copy: look at the last one there, and make it taller if its end is missing");
            }
            let text = Text::Own {
                xml: &inner,
                chain: Some(self.chains),
            };
            out.push_str(&self.box_on_page(frame, Spot::of(frame), &text, false));
            return Ok(());
        }
        // Word's letters may take more room than the PDF's. A box that no
        // one sees grows with its text, so nothing is cut off; one with a
        // colour or an outline keeps its size while the text should fit.
        let mut spot = Spot::of(frame);
        let needed = needed + 2.0 * f64::from(frame.inset) / TENTHS_PER_MM;
        let full = needed > spot.h;
        if full {
            self.warn("a frame on a free-layout page may be too low for what it holds: it is made higher in the Word copy, where the PDF cuts it off");
        }
        let grows = full || (frame.fill.is_none() && frame.line.is_none());
        spot.h = spot.h.max(needed);
        let text = Text::Own {
            xml: &inner,
            chain: None,
        };
        out.push_str(&self.box_on_page(frame, spot, &text, grows));
        Ok(())
    }

    /// Whether a frame's only block is a picture placed on the page: Word has
    /// captions, comments and tracked changes only where there is text.
    fn stands_alone(&self, block: &Block) -> bool {
        let caption = match &block.content {
            BlockContent::Image { caption, .. } | BlockContent::Chart { caption, .. } => caption,
            _ => return false,
        };
        caption.is_empty() && block.track.is_none() && !self.comments.has(block)
    }

    fn picture_on_page(
        &mut self,
        block: &Block,
        frame: &Frame,
        out: &mut String,
    ) -> Result<(), DocxError> {
        let (drawn, place) = match &block.content {
            BlockContent::Image { place, .. } => (self.drawn_image(block)?, *place),
            BlockContent::Chart {
                chart,
                width,
                place,
                caption,
                ..
            } => (self.drawn_chart(chart, *width, caption)?, *place),
            _ => return Ok(()),
        };
        let Some(d) = drawn else { return Ok(()) };
        if frame.fill.is_some() || frame.line.is_some() {
            out.push_str(&self.drawing(frame, Drawing::Rectangle));
        }
        let inset = f64::from(frame.inset) / TENTHS_PER_MM;
        let (_, inner_h) = frame.inner();
        let spare = self.text_width_mm - d.room.0;
        let left = match place {
            Placement::Left => 0.0,
            Placement::Center => spare / 2.0,
            Placement::Right => spare,
        };
        let spot = Spot::of(frame);
        // Word places a turned picture by its size before it is turned.
        let (w, h) = d.size;
        let mut at = Spot {
            x: spot.x + inset + left + (d.room.0 - w) / 2.0,
            y: spot.y + inset + (d.room.1 - h) / 2.0,
            w,
            h,
        };
        // What the frame is too low for is cut off, as in the PDF.
        let mut crop = String::new();
        let room = f64::from(inner_h) / TENTHS_PER_MM;
        if h > room + 0.05 && d.shape.is_plain() {
            #[allow(clippy::cast_possible_truncation)]
            let cut = ((1.0 - room / h) * 100_000.0).round() as i64;
            crop = format!("<a:srcRect b=\"{cut}\"/>");
            at.h = room;
        }
        let (start, end) = self.bookmark(&block.id);
        out.push_str(&start);
        out.push_str(&self.drawn_at(&d, at, &crop));
        out.push_str(&end);
        Ok(())
    }

    fn drawn_at(&mut self, d: &Drawn, at: Spot, crop: &str) -> String {
        self.drawing_id += 1;
        let id = self.drawing_id;
        let inner = graphic(&d.pic, (at.w, at.h), &d.shape, &d.alt, (id, crop));
        let anchor = anchored(id, at, &d.shape.around, &inner);
        format!("<w:r><w:drawing>{anchor}</w:drawing></w:r>")
    }

    /// A shape as large as its frame, in the frame's colours.
    fn drawing(&mut self, frame: &Frame, shape: Drawing) -> String {
        let spot = Spot::of(frame);
        let (name, form) = match shape {
            Drawing::Rectangle => ("Rectangle", RECT.to_owned()),
            Drawing::RoundedRectangle => {
                // The corners of the PDF, as a part of the shorter side.
                let side = spot.w.min(spot.h).max(0.1);
                let round = (side * 0.15).min(6.0) / side * 100_000.0;
                (
                    "Rounded rectangle",
                    format!(
                        "<a:prstGeom prst=\"roundRect\"><a:avLst><a:gd name=\"adj\" fmla=\"val {round:.0}\"/></a:avLst></a:prstGeom>"
                    ),
                )
            }
            Drawing::Ellipse => (
                "Ellipse",
                "<a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom>".to_owned(),
            ),
            Drawing::Line => (
                "Line",
                "<a:prstGeom prst=\"line\"><a:avLst/></a:prstGeom>".to_owned(),
            ),
        };
        let is_line = shape == Drawing::Line;
        let fill = fill(frame.fill.as_ref().filter(|_| !is_line));
        let line = match &frame.line {
            None if is_line => {
                "<a:ln w=\"6350\"><a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill></a:ln>"
                    .to_owned()
            }
            l => outline(l.as_ref()),
        };
        self.drawing_id += 1;
        let id = self.drawing_id;
        // Decoration: a screen reader passes over it, as in the PDF.
        let about = format!(
            "<wp:docPr id=\"{id}\" name=\"{name} {id}\"><a:extLst><a:ext uri=\"{{C183D7F6-B498-43B3-948B-1728B52AA6E4}}\"><adec:decorative xmlns:adec=\"http://schemas.microsoft.com/office/drawing/2017/decorative\" val=\"1\"/></a:ext></a:extLst></wp:docPr><wp:cNvGraphicFramePr/>"
        );
        shape_run(
            id,
            spot,
            &about,
            "<wps:cNvSpPr/>",
            &format!("{form}{fill}{line}"),
            "<wps:bodyPr/>",
        )
    }

    /// A text box at `spot` with the look of `frame`. With `grows`, Word makes
    /// it as tall as its text.
    fn box_on_page(&mut self, frame: &Frame, spot: Spot, text: &Text<'_>, grows: bool) -> String {
        self.drawing_id += 1;
        let id = self.drawing_id;
        let inset = emu(f64::from(frame.inset) / TENTHS_PER_MM);
        let content = match text {
            Text::Own { xml, chain } => {
                let chain = chain.map_or_else(String::new, |n| format!(" id=\"{n}\""));
                format!("<wps:txbx{chain}><w:txbxContent>{xml}</w:txbxContent></wps:txbx>")
            }
            Text::Linked { chain, nth } => {
                format!("<wps:linkedTxbx id=\"{chain}\" seq=\"{nth}\"/>")
            }
        };
        let fit = if grows {
            "<a:spAutoFit/>"
        } else {
            "<a:noAutofit/>"
        };
        let about =
            format!("<wp:docPr id=\"{id}\" name=\"Text box {id}\"/><wp:cNvGraphicFramePr/>");
        let look = format!(
            "{RECT}{}{}",
            fill(frame.fill.as_ref()),
            outline(frame.line.as_ref())
        );
        let rest = format!(
            "{content}<wps:bodyPr rot=\"0\" vert=\"horz\" wrap=\"square\" lIns=\"{inset}\" tIns=\"{inset}\" rIns=\"{inset}\" bIns=\"{inset}\" anchor=\"t\" anchorCtr=\"0\">{fit}</wps:bodyPr>"
        );
        shape_run(id, spot, &about, "<wps:cNvSpPr txBox=\"1\"/>", &look, &rest)
    }

    /// About how tall a block is in the frame being written.
    fn block_height_mm(&self, block: &Block) -> f64 {
        let width = self.text_width_mm;
        let line = self.input.theme.typography.body_size_pt * 1.36 * PT;
        let below = |caption: &[Inline]| if caption.is_empty() { 0.0 } else { CAPTION_MM };
        match &block.content {
            BlockContent::Table { table, caption, .. } => {
                let rows = self.input.data.table(table).map_or(0, |t| t.rows.len()) + 1;
                #[allow(clippy::cast_precision_loss)]
                let rows = rows as f64;
                rows * (line + 1.4) + CAPTION_MM.max(below(caption))
            }
            BlockContent::Image { asset, caption, .. } => {
                let room = Room {
                    width,
                    height: None,
                };
                let bytes = self.input.assets.get(asset.as_str());
                let size = bytes.and_then(|b| PictureBox::of(&block.content, b, room));
                size.map_or(0.0, |s| s.box_height) + below(caption)
            }
            BlockContent::Chart { chart, caption, .. } => {
                let high = self.charts.get(chart).map_or(0.0, |p| width * p.aspect);
                let most = self.frame_height_mm.unwrap_or(high);
                (high + below(caption)).min(most)
            }
            BlockContent::Equation { .. } => 2.0 * line,
            _ => self.height_mm(block, 1.0, width),
        }
    }
}

const RECT: &str = "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>";

fn solid(c: &Color) -> String {
    format!(
        "<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>",
        hex(c.as_str())
    )
}

fn fill(color: Option<&Color>) -> String {
    color.map_or_else(|| "<a:noFill/>".into(), solid)
}

fn outline(line: Option<&FrameLine>) -> String {
    line.map_or_else(
        || "<a:ln><a:noFill/></a:ln>".into(),
        |l| {
            format!(
                "<a:ln w=\"{}\">{}<a:miter lim=\"800000\"/></a:ln>",
                emu(f64::from(l.width) / TENTHS_PER_MM),
                solid(&l.color)
            )
        },
    )
}

/// A drawing placed from the page's corner, over the ones before it. `inner`
/// is all from `wp:docPr` on.
fn anchored(id: u32, at: Spot, around: &str, inner: &str) -> String {
    let around = if around.is_empty() {
        "<wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>"
    } else {
        around
    };
    format!(
        "<wp:anchor distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" simplePos=\"0\" relativeHeight=\"{id}\" behindDoc=\"0\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"1\">\
         <wp:simplePos x=\"0\" y=\"0\"/>\
         <wp:positionH relativeFrom=\"page\"><wp:posOffset>{}</wp:posOffset></wp:positionH>\
         <wp:positionV relativeFrom=\"page\"><wp:posOffset>{}</wp:posOffset></wp:positionV>\
         <wp:extent cx=\"{}\" cy=\"{}\"/>{around}<wp:wrapNone/>{inner}</wp:anchor>",
        emu(at.x),
        emu(at.y),
        emu(at.w),
        emu(at.h),
    )
}

/// One of Word's shapes placed on the page: `about` it, its `kind`, its `look`
/// and the `rest` (what it holds).
fn shape_run(id: u32, at: Spot, about: &str, kind: &str, look: &str, rest: &str) -> String {
    let (cx, cy) = (emu(at.w), emu(at.h));
    let inner = format!(
        "{about}<a:graphic><a:graphicData uri=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\"><wps:wsp>{kind}\
         <wps:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>{look}</wps:spPr>{rest}\
         </wps:wsp></a:graphicData></a:graphic>"
    );
    format!(
        "<w:r><mc:AlternateContent><mc:Choice Requires=\"wps\"><w:drawing>{}</w:drawing></mc:Choice><mc:Fallback/></mc:AlternateContent></w:r>",
        anchored(id, at, "", &inner)
    )
}
