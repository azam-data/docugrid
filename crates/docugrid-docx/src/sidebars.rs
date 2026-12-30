//! Sidebars, pull quotes and key figures (Phase 14) as Word's text boxes,
//! which the text goes around.
//!
//! A box is anchored at the end of the paragraph it stands beside, level with
//! its top: so it is where the PDF has it, and its text comes after that
//! paragraph's for whatever reads the file in order.

use std::fmt::Write as _;
use std::ops::Range;

use docugrid_ast::{
    Block, BlockContent, Color, Inline, ListItem, Marks, ParagraphBorder, Sidebar, SidebarRun,
    SidebarSide, SidebarText, TENTHS_PER_MM, WRAP_GAP_MM,
};

use super::{DocxError, Writer, emu, half_points, hex};

/// A letter's width on average, by the size of the text: for how tall a box
/// is at first. Word fits it to the text itself.
const LETTER_WIDTH_EM: f64 = 0.52;

/// What the words of a quote or key figure have when they say nothing else.
#[derive(Debug, Clone)]
pub(crate) struct LargeText(Marks);

impl LargeText {
    /// `marks` with it.
    pub(crate) fn under(&self, marks: &Marks) -> Marks {
        let large = &self.0;
        let mut out = marks.clone();
        out.bold |= large.bold;
        out.italic |= large.italic;
        out.size_half_pt = out.size_half_pt.or(large.size_half_pt);
        out.color = out.color.or_else(|| large.color.clone());
        out
    }
}

impl Writer<'_> {
    /// How the words of paragraph `n` of a box are set.
    fn large_text(&self, text: SidebarText, n: usize) -> Option<LargeText> {
        let typo = &self.input.theme.typography;
        text.stands_out(n).then(|| {
            LargeText(Marks {
                bold: text == SidebarText::KeyFigure,
                italic: text == SidebarText::Quote,
                size_half_pt: u16::try_from(half_points(typo.body_size_pt * text.scale(n))).ok(),
                color: Color::new(&typo.heading_color).ok(),
                ..Marks::default()
            })
        })
    }

    /// Writes the box that starts at `blocks[at]`, if one does, and returns
    /// the block after it.
    pub(crate) fn sidebar(
        &mut self,
        blocks: &[Block],
        range: &Range<usize>,
        at: usize,
        body: &mut String,
    ) -> Result<Option<usize>, DocxError> {
        let (Some(run), Some(s)) = (SidebarRun::at(blocks, range, at), &blocks[at].sidebar) else {
            return Ok(None);
        };
        let around = self.part_cols <= 1 && s.has_room(self.text_width_mm);
        let width = s.width_mm().min(self.text_width_mm);
        let inset = f64::from(s.inset) / TENTHS_PER_MM;
        let inner_mm = (width - 2.0 * inset).max(1.0);

        let outside = std::mem::replace(&mut self.text_width_mm, inner_mm);
        let last = run.blocks.end - 1;
        let mut inner = String::new();
        let mut height = 2.0 * inset;
        let mut done = Ok(());
        self.in_box = Some("a sidebar");
        for (n, i) in run.blocks.clone().enumerate() {
            let block = edged(&blocks[i], s, n == 0, i == last);
            self.large = self.large_text(s.text, n);
            let start = inner.len();
            done = self.block(&block, &mut inner);
            if done.is_err() {
                break;
            }
            self.comments.on_block(&block, &mut inner, start);
            height += self.height_mm(&block, s.text.scale(n), inner_mm);
        }
        self.in_box = None;
        self.large = None;
        self.text_width_mm = outside;
        done?;

        let shape = self.text_box(s, (width, height), around, &inner);
        // In the paragraph it stands beside; else in a line of no height.
        match body.strip_suffix("</w:p>").map(str::len) {
            Some(end) if around && run.beside => body.insert_str(end, &shape),
            _ => {
                let _ = write!(
                    body,
                    "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/></w:pPr>{shape}</w:p>"
                );
            }
        }
        Ok(Some(run.blocks.end))
    }

    /// A text box `size` large, in mm, that holds the paragraphs `inner`.
    fn text_box(
        &mut self,
        s: &Sidebar,
        (width, height): (f64, f64),
        around: bool,
        inner: &str,
    ) -> String {
        self.drawing_id += 1;
        let id = self.drawing_id;
        let (cx, cy) = (emu(width), emu(height));
        let gap = emu(WRAP_GAP_MM);
        let side = match s.side {
            SidebarSide::Left => "left",
            SidebarSide::Right => "right",
        };
        let from = if around { "margin" } else { "column" };
        let wrap = if around {
            "<wp:wrapSquare wrapText=\"bothSides\"/>"
        } else {
            "<wp:wrapTopAndBottom/>"
        };
        let solid = |c: &Color| {
            format!(
                "<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>",
                hex(c.as_str())
            )
        };
        let fill = s.fill.as_ref().map_or("<a:noFill/>".into(), solid);
        // A quote's lines are its paragraphs' borders (`edged`).
        let line = match &s.line {
            Some(l) if s.text == SidebarText::Normal => format!(
                "<a:ln w=\"{}\">{}</a:ln>",
                emu(f64::from(l.width) / TENTHS_PER_MM),
                solid(&l.color)
            ),
            _ => "<a:ln><a:noFill/></a:ln>".into(),
        };
        let inset = emu(f64::from(s.inset) / TENTHS_PER_MM);
        let name = match s.text {
            SidebarText::Normal => "Sidebar",
            SidebarText::Quote => "Pull quote",
            SidebarText::KeyFigure => "Key figure",
        };
        format!(
            "<w:r><mc:AlternateContent><mc:Choice Requires=\"wps\"><w:drawing>\
             <wp:anchor distT=\"0\" distB=\"{below}\" distL=\"{gap}\" distR=\"{gap}\" simplePos=\"0\" relativeHeight=\"{id}\" behindDoc=\"0\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"0\">\
             <wp:simplePos x=\"0\" y=\"0\"/>\
             <wp:positionH relativeFrom=\"{from}\"><wp:align>{side}</wp:align></wp:positionH>\
             <wp:positionV relativeFrom=\"paragraph\"><wp:posOffset>0</wp:posOffset></wp:positionV>\
             <wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>{wrap}\
             <wp:docPr id=\"{id}\" name=\"{name} {id}\"/><wp:cNvGraphicFramePr/>\
             <a:graphic><a:graphicData uri=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\"><wps:wsp>\
             <wps:cNvSpPr txBox=\"1\"/>\
             <wps:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>{fill}{line}</wps:spPr>\
             <wps:txbx><w:txbxContent>{inner}</w:txbxContent></wps:txbx>\
             <wps:bodyPr rot=\"0\" vert=\"horz\" wrap=\"square\" lIns=\"{inset}\" tIns=\"{inset}\" rIns=\"{inset}\" bIns=\"{inset}\" anchor=\"t\" anchorCtr=\"0\"><a:spAutoFit/></wps:bodyPr>\
             </wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback/></mc:AlternateContent></w:r>",
            below = emu(3.0),
        )
    }

    /// About how tall a block is with its words `scale` times as large, in a
    /// box `width_mm` wide inside.
    pub(crate) fn height_mm(&self, block: &Block, scale: f64, width_mm: f64) -> f64 {
        let typo = &self.input.theme.typography;
        let pt = |pt: f64| pt * 25.4 / 72.0;
        let size = match &block.content {
            BlockContent::Heading { level, .. } => typo.heading_size_pt.of(*level),
            _ => typo.body_size_pt * scale,
        };
        let line = pt(size * typo.line_pitch_em().max(1.36));
        let letter = pt(size) * LETTER_WIDTH_EM;
        lengths(block)
            .into_iter()
            .map(|letters| {
                #[allow(clippy::cast_precision_loss)]
                let lines = (letters as f64 * letter / width_mm).ceil().max(1.0);
                lines * line + pt(typo.body_size_pt * 0.7)
            })
            .sum()
    }
}

/// `block` with the lines above and below a quote or key figure, where it is
/// the box's `first` or `last`.
fn edged(block: &Block, s: &Sidebar, first: bool, last: bool) -> Block {
    let mut block = block.clone();
    let Some(line) = &s.line else { return block };
    if s.text == SidebarText::Normal || !(first || last) || block.format.border.is_some() {
        return block;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let width = (f64::from(line.width) * 72.0 / 25.4).round().clamp(
        f64::from(ParagraphBorder::MIN_WIDTH_TENTHS_PT),
        f64::from(ParagraphBorder::MAX_WIDTH_TENTHS_PT),
    ) as u8;
    block.format.border = Some(ParagraphBorder {
        top: first,
        bottom: last,
        width_tenths_pt: width,
        color: Some(line.color.as_str().to_owned()),
        ..ParagraphBorder::divider()
    });
    block
}

/// How many letters each of its paragraphs has, about.
fn lengths(block: &Block) -> Vec<usize> {
    fn count(inlines: &[Inline]) -> usize {
        inlines
            .iter()
            .map(|i| match i {
                Inline::Text { text, .. } => text.chars().count(),
                _ => 8,
            })
            .sum()
    }
    fn items(list: &[ListItem], out: &mut Vec<usize>) {
        for item in list {
            // The mark's room.
            out.push(count(&item.inlines) + 6);
            items(&item.children, out);
        }
    }
    match &block.content {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
            vec![count(inlines)]
        }
        BlockContent::List { items: list, .. } => {
            let mut out = Vec::new();
            items(list, &mut out);
            out
        }
        _ => Vec::new(),
    }
}
