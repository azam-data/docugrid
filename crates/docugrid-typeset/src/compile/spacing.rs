//! Spacing, line spacing, indents, tab stops, page flow, borders and
//! shading of the text, and line numbers (Phase WP;
//! `docugrid_ast::ParagraphFormat`, `theme::LineNumbers`).
//!
//! Typst measures the space between two blocks from the baseline of the
//! upper one's last line to the top of the letters below, where Word and
//! people count from line to line: with no space, the lines of two
//! paragraphs are as far apart as those of one. So the gap written here is
//! the lower block's line spacing plus the space between them. It is written
//! only between blocks where one says something about it, as weak spacing,
//! which takes the place of Typst's own and falls away at the top of a page
//! or column.

use std::fmt::Write as _;

use docugrid_ast::{
    Align, Block, BlockContent, BorderStyle, Inline, ParagraphBorder, ParagraphFormat, TabAlign,
    TabLeader,
};

use super::characters::DropLetter;
use super::{Ctx, lit, num, rgb};
use crate::theme::{LineRestart, MasterPage, Typography};

/// The height of capitals in Noto Sans, by its size: what a line takes in
/// Typst besides the space between the lines.
pub(super) const CAP_HEIGHT_EM: f64 = 0.714;

impl Typography {
    /// The distance between baselines in the body text, by its size.
    #[must_use]
    pub fn line_pitch_em(&self) -> f64 {
        CAP_HEIGHT_EM + self.leading_em
    }

    /// Typst's space between lines spaced `percent` of the report's own.
    fn leading_at(&self, percent: u16) -> f64 {
        (self.line_pitch_em() * f64::from(percent) / 100.0 - CAP_HEIGHT_EM).max(0.0)
    }

    /// The report's own space above and below a block, in points, when the
    /// block says nothing: Typst's, less a line's own (see the module).
    fn own_space_pt(&self, content: &BlockContent) -> (f64, f64) {
        let line = self.leading_em * self.body_size_pt;
        if let BlockContent::Heading { level, .. } = content {
            // `HeadingElem::show_set` in Typst.
            let (above, scale) = match level {
                0 | 1 => (1.8, 1.4),
                2 => (1.44, 1.2),
                _ => (1.44, 1.0),
            };
            let size = self.heading_size_pt.of(*level) / scale;
            return (
                (above * size - line).max(0.0),
                (0.75 * size - line).max(0.0),
            );
        }
        (0.0, (1.2 * self.body_size_pt - line).max(0.0))
    }
}

impl Ctx<'_> {
    /// The space before `blocks[at]` when it or the block above it sets
    /// some, as markup; empty where Typst's own is right. `top` says that
    /// the first block starts a page.
    pub(super) fn gap(&self, blocks: &[Block], at: usize, top: bool) -> String {
        let block = &blocks[at];
        let typo = &self.input.theme.typography;
        let above = self.above(blocks, at).map(|i| &blocks[i]);
        // Not in page columns, where a block can't break the page (its
        // markup is inside the run's container).
        let break_before = block.format.page_break_before && !self.col_breaks;
        let starts_page = break_before
            || match above {
                None => top,
                Some(b) => matches!(b.content, BlockContent::PageBreak),
            };
        if starts_page {
            // As in Word, the space above a block holds after a page break.
            let brk = if break_before {
                "#pagebreak(weak: true)\n"
            } else {
                ""
            };
            return match block.format.space_before_pt {
                Some(pt) if pt > 0 => format!("{brk}#v({pt}pt)\n"),
                _ => brk.to_owned(),
            };
        }
        let (before, line) = (block.format.space_before_pt, block.format.line_percent);
        let after = above.and_then(|b| b.format.space_after_pt);
        if before.is_none() && after.is_none() && line.is_none() {
            return String::new();
        }
        let before = before.map_or_else(|| typo.own_space_pt(&block.content).0, f64::from);
        let after = after.map_or_else(
            || above.map_or(0.0, |b| typo.own_space_pt(&b.content).1),
            f64::from,
        );
        let lines = typo.leading_at(line.unwrap_or(100)) * self.text_size_pt(block);
        format!("#v({}pt, weak: true)\n", num(before.max(after) + lines))
    }

    /// The large first letter of a paragraph that has one.
    pub(super) fn drop_letter(&self, block: &Block) -> Option<DropLetter> {
        let drop = block.drop_cap()?;
        let typo = &self.input.theme.typography;
        let lines = block.format.line_percent.unwrap_or(100);
        let pitch = typo.leading_at(lines) + CAP_HEIGHT_EM;
        Some(DropLetter {
            len: drop.len,
            height_em: (f64::from(drop.lines - 1) * pitch + CAP_HEIGHT_EM)
                * self.text_size_pt(block)
                / typo.body_size_pt,
            rtl: block.is_rtl(),
        })
    }

    /// A paragraph's text with its line spacing, first line and justifying.
    /// These go on the paragraph itself: a `#set` would go on into the
    /// blocks after it.
    pub(super) fn paragraph(&self, block: &Block, align: Align, inner: String) -> String {
        let mut args = Vec::new();
        if align == Align::Justify {
            args.push("justify: true".to_owned());
        }
        if let Some(leading) = self.leading(block) {
            args.push(format!("leading: {leading}"));
        }
        // A large first letter stands at the edge, the lines beside it.
        let drop = block.drop_cap();
        let first = match drop {
            Some(_) => 0.0,
            None => self.indents(block).first_line,
        };
        if first > 0.0 {
            args.push(format!(
                "first-line-indent: (amount: {}mm, all: true)",
                num(first)
            ));
        } else if first < 0.0 {
            args.push(format!("hanging-indent: {}mm", num(-first)));
        }
        let inner = if self.tabbed {
            self.tab_stops(block, inner)
        } else {
            inner
        };
        let inner = match drop {
            // The label is for our Typst (`vendor/typst-layout`).
            Some(d) => format!("#par({})[{inner}]<dg-drop-{}>", args.join(", "), d.lines),
            None if args.is_empty() => inner,
            None => format!("#par({})[{inner}]", args.join(", ")),
        };
        aligned(align, inner)
    }

    /// The line spacing of a heading or a list, with everything in it.
    pub(super) fn line_spacing(&self, block: &Block, inner: String) -> String {
        match self.leading(block) {
            Some(leading) => format!("#[#set par(leading: {leading})\n{inner}]"),
            None => inner,
        }
    }

    /// The size of a paragraph's or list's words when they set none
    /// themselves: its style's, or the report's own.
    fn text_size_pt(&self, block: &Block) -> f64 {
        let theme = &self.input.theme;
        match block.style_text(&theme.styles).and_then(|t| t.size_half_pt) {
            Some(half) if !matches!(block.content, BlockContent::Heading { .. }) => {
                f64::from(half) / 2.0
            }
            _ => theme.typography.body_size_pt,
        }
    }

    /// The space between a block's lines, where Typst's own isn't right: its
    /// line spacing, by the size of its style's words.
    fn leading(&self, block: &Block) -> Option<String> {
        let typo = &self.input.theme.typography;
        let size = self.text_size_pt(block);
        #[allow(clippy::float_cmp)] // the same number, not worked out
        if size != typo.body_size_pt {
            let percent = block.format.line_percent.unwrap_or(100);
            return Some(format!("{}pt", num(typo.leading_at(percent) * size)));
        }
        let percent = block.format.line_percent?;
        Some(format!("{}em", num(typo.leading_at(percent))))
    }

    /// `inner` between the block's indents.
    pub(super) fn indented(&self, block: &Block, inner: String) -> String {
        let i = self.indents(block);
        if i.start <= 0.0 && i.end <= 0.0 {
            return inner;
        }
        let (left, right) = if block.is_rtl() {
            (i.end, i.start)
        } else {
            (i.start, i.end)
        };
        let sides = format!("left: {}mm, right: {}mm", num(left), num(right));
        if self.wrapping {
            // The same room, but its text can go around a picture.
            return format!("#block(width: 100%, inset: ({sides}))[{inner}]");
        }
        format!("#pad({sides})[{inner}]")
    }

    /// A paragraph's text with its tab stops (see [`TAB_FN`]): the stops for
    /// the tabs in it, and the marks of its start and end.
    fn tab_stops(&self, block: &Block, inner: String) -> String {
        let i = self.indents(block);
        let lead = i.start + i.first_line.max(0.0);
        let stops: String = block
            .format
            .tabs
            .iter()
            .map(|t| {
                let align = match t.align {
                    TabAlign::Start => "start",
                    TabAlign::Center => "center",
                    TabAlign::End => "end",
                    TabAlign::Decimal => "decimal",
                };
                let leader = match t.leader {
                    TabLeader::None => "none",
                    TabLeader::Dots => "dots",
                    TabLeader::Dashes => "dashes",
                    TabLeader::Line => "line",
                };
                format!(
                    "(pos: {}mm, align: {}, leader: {}),",
                    num(f64::from(t.at_tenths_mm) / 10.0),
                    lit(align),
                    lit(leader)
                )
            })
            .collect();
        format!(
            "#[#let dg-tab-here = dg-tab.with(({stops}), {}mm, {}, {}mm)\n#metadata(none)<dg-ta>{inner}#metadata(\"e\")<dg-tb>#box(width: 0pt)]",
            num(lead),
            block.is_rtl(),
            num(ParagraphFormat::DEFAULT_TAB_MM),
        )
    }

    /// The block's markup kept on the page with the next block, or kept
    /// whole, or with single lines allowed at a page's top or foot.
    pub(super) fn flow(block: &Block, inner: String) -> String {
        let f = &block.format;
        let inner = if f.allow_lone_lines {
            format!("#[#set text(costs: (widow: 0%, orphan: 0%))\n{inner}\n]")
        } else {
            inner
        };
        if !(f.keep_with_next || f.keep_together) {
            return inner;
        }
        format!(
            "#block(sticky: {}, breakable: {})[{inner}]",
            f.keep_with_next, !f.keep_together
        )
    }

    /// `inner` in the block's border and on its shading, inside its
    /// indents. A double border is two frames, as far apart as they are
    /// thick.
    pub(super) fn boxed(&self, block: &Block, inner: String) -> String {
        let f = &block.format;
        let border = f.border.as_ref().filter(|b| !b.is_none());
        if border.is_none() && f.shading.is_none() {
            return inner;
        }
        let rtl = block.is_rtl();
        // Top, bottom, left, right: whether each edge has a line.
        let edges = border.map_or([false; 4], |b| {
            let (left, right) = if rtl {
                (b.end, b.start)
            } else {
                (b.start, b.end)
            };
            [b.top, b.bottom, left, right]
        });
        let names = ["top", "bottom", "left", "right"];
        let pad = border.map_or(0.0, |b| f64::from(b.padding_tenths_mm) / 10.0);
        // Room inside the frame: the padding at an edge with a line, a
        // little round shading where there is none.
        let inset = |shaded: bool| {
            let sides: Vec<String> = names
                .iter()
                .zip(edges)
                .map(|(name, line)| {
                    let mm = if line {
                        pad
                    } else if shaded {
                        1.0
                    } else {
                        0.0
                    };
                    format!("{name}: {}mm", num(mm))
                })
                .collect();
            sides.join(", ")
        };
        let stroke = border.map(|b| {
            let line = self.border_line(b);
            let sides: Vec<String> = names
                .iter()
                .zip(edges)
                .filter(|(_, line)| *line)
                .map(|(name, _)| format!("{name}: {line}"))
                .collect();
            sides.join(", ")
        });
        let mut args = String::from("width: 100%");
        if let Some(fill) = &f.shading {
            let _ = write!(args, ", fill: {}", rgb(fill));
        }
        let shaded = f.shading.is_some();
        match (border, stroke) {
            (Some(b), Some(stroke)) if b.style == BorderStyle::Double => {
                let gap = f64::from(b.width_tenths_pt) / 10.0;
                let outer: Vec<String> = names
                    .iter()
                    .zip(edges)
                    .map(|(name, line)| {
                        format!(
                            "{name}: {}pt",
                            if line { num(gap * 2.0) } else { "0".into() }
                        )
                    })
                    .collect();
                format!(
                    "#block({args}, stroke: ({stroke}), inset: ({}))[#block(width: 100%, stroke: ({stroke}), inset: ({}))[{inner}]]",
                    outer.join(", "),
                    inset(false)
                )
            }
            (_, Some(stroke)) => format!(
                "#block({args}, stroke: ({stroke}), inset: ({}))[{inner}]",
                inset(shaded)
            ),
            _ => format!("#block({args}, inset: ({}))[{inner}]", inset(shaded)),
        }
    }

    /// A border's line as a Typst stroke: the text's colour when it has
    /// none.
    fn border_line(&self, b: &ParagraphBorder) -> String {
        let dash = match b.style {
            BorderStyle::Solid | BorderStyle::Double => "solid",
            BorderStyle::Dashed => "dashed",
            BorderStyle::Dotted => "dotted",
        };
        let color = b
            .color
            .as_deref()
            .unwrap_or(&self.input.theme.typography.text_color);
        format!(
            "(paint: {}, thickness: {}pt, dash: \"{dash}\")",
            rgb(color),
            num(f64::from(b.width_tenths_pt) / 10.0)
        )
    }

    /// A section's line numbers, after its `#set page`: written for every
    /// section once a Master Page of the report has them, as a section
    /// takes on the set rules of the one before. A section that starts them
    /// again also gets a `<dg-lnr>` mark after its head (see
    /// `vendor/typst-layout`, `has_line_reset`).
    pub(super) fn line_numbers(&self, mp: &MasterPage, out: &mut String) {
        let pages = &self.input.theme.master_pages;
        if pages.values().all(|m| m.line_numbers.is_none()) {
            return;
        }
        let Some(l) = mp.line_numbers else {
            out.push_str("#set par.line(numbering: none)\n");
            return;
        };
        let scope = if l.restart == LineRestart::Page {
            "page"
        } else {
            "document"
        };
        let _ = writeln!(
            out,
            "#set par.line(numbering: n => if calc.rem(n, {}) == 0 {{ text(size: 0.8em, fill: rgb(\"#6B7280\"), str(n)) }}, numbering-scope: \"{scope}\")",
            l.every.max(1)
        );
    }

    fn indents(&self, block: &Block) -> docugrid_ast::Indents {
        let width = if block.spans_columns() {
            self.text_mm
        } else {
            self.column_mm
        };
        block.format.indents(&block.content, width)
    }
}

/// `inner` standing at the middle or the end of its lines. Text that is
/// justified is a matter of its paragraph (`par`).
fn aligned(align: Align, inner: String) -> String {
    match align {
        Align::Start | Align::Justify => inner,
        Align::Center => format!("#align(center)[{inner}]"),
        Align::End => format!("#align(end)[{inner}]"),
    }
}

/// As [`aligned`], for a heading.
pub(super) fn aligned_heading(align: Align, heading: String) -> String {
    match align {
        Align::Justify => format!("#[#set par(justify: true)\n{heading}]"),
        _ => aligned(align, heading),
    }
}

/// Whether a paragraph's own text has a tab: it is then laid out with tab
/// stops, its own or Word's every 12.7 mm.
pub(super) fn has_tab(inlines: &[Inline]) -> bool {
    inlines
        .iter()
        .any(|i| matches!(i, Inline::Text { text, .. } if text.contains('\t')))
}

/// Tab stops (Phase WP session 5). Typst has none, so the text of a
/// paragraph with tabs is cut after each tab, and [`TAB_MARK`] follows it:
/// a `<dg-tb>` mark (value `"t"`), the room up to the stop, and a `<dg-te>`
/// mark. The paragraph starts with a `<dg-ta>` mark and ends with a
/// `<dg-tb>` of value `"e"`, as a line break does with `"z"`
/// ([`LINE_END_MARK`]); with a decimal stop the text is cut before each
/// `.` too, for a `<dg-td>` mark ([`DECIMAL_MARK`]). Each piece of the text
/// is a run of its own in the live layout, so the map of the text knows
/// where it starts in its text. (A show rule would leave the text whole,
/// but Typst then counts the letters after a tab from the tab, and the
/// caret would land in the wrong place.)
///
/// From the previous layout pass, `dg-tab` finds where the paragraph starts
/// (`lead` is how far that is from the column's start; `rtl` measures from
/// the right), the first tab of its line, and the width of the text after
/// each tab (from its `<dg-te>` to the next `<dg-tb>`, when that is on the
/// same line). Going along the line from that first tab, it places each tab
/// at its stop: the first stop beyond it, or the next of Word's every `dflt`.
/// Each room is worked out from widths and the first tab's place, which do
/// not move with the rooms, so the layout settles in two or three passes
/// however many tabs a line has.
pub(super) const TAB_FN: &str = concat!(
    "#let dg-tab-room(stops, lead, rtl, dflt, me) = {\n",
    "  let none-room = (0.5em, \"none\")\n",
    "  let anchors = query(selector(<dg-ta>).before(me))\n",
    "  if anchors.len() == 0 { return none-room }\n",
    "  let a = anchors.last().location()\n",
    "  let ap = a.position()\n",
    "  let sg = if rtl { -1 } else { 1 }\n",
    "  let rel(p) = sg * (p.x - ap.x) + lead\n",
    "  let same(p, q) = p.page == q.page and calc.abs((p.y - q.y).pt()) < 0.5\n",
    "  let marks = query(selector(<dg-tb>).after(a))\n",
    "  let stop-at = marks.position(m => m.value == \"e\")\n",
    "  if stop-at != none { marks = marks.slice(0, stop-at + 1) }\n",
    "  let ends = query(selector(<dg-te>).after(a))\n",
    "  let dots = query(selector(<dg-td>).after(a)).map(d => d.location().position())\n",
    "  let before = query(selector(<dg-tb>).before(me))\n",
    "  if before.len() == 0 { return none-room }\n",
    "  let mine = before.last().location()\n",
    "  let k = marks.position(m => m.location() == mine)\n",
    "  if k == none or k + 1 >= marks.len() { return none-room }\n",
    "  let nth = ()\n",
    "  let c = 0\n",
    "  for m in marks {\n",
    "    nth.push(c)\n",
    "    if m.value == \"t\" { c += 1 }\n",
    "  }\n",
    "  if ends.len() < c { return none-room }\n",
    "  let pk = marks.at(k).location().position()\n",
    "  let first = k\n",
    "  while first > 0 and marks.at(first - 1).value == \"t\" and same(marks.at(first - 1).location().position(), pk) { first -= 1 }\n",
    "  let x = rel(marks.at(first).location().position())\n",
    "  let room = none-room\n",
    "  for i in range(first, k + 1) {\n",
    "    let te = ends.at(nth.at(i)).location().position()\n",
    "    let nx = marks.at(i + 1).location().position()\n",
    "    let w = 0pt\n",
    "    if same(te, nx) and sg * (nx.x - te.x) > 0pt { w = sg * (nx.x - te.x) }\n",
    "    let d = dots.find(p => same(p, te) and sg * (p.x - te.x) >= 0pt and sg * (nx.x - p.x) >= 0pt)\n",
    "    let wd = if d == none { w } else { sg * (d.x - te.x) }\n",
    "    let st = stops.find(s => s.pos > x + 0.5pt)\n",
    "    if st == none { st = (pos: (calc.floor(x / dflt) + 1) * dflt, align: \"start\", leader: \"none\") }\n",
    "    let off = 0pt\n",
    "    if st.align == \"center\" { off = w / 2 } else if st.align == \"end\" { off = w } else if st.align == \"decimal\" { off = wd }\n",
    "    let gap = st.pos - x - off\n",
    "    if gap < 0pt { gap = 0pt }\n",
    "    room = (gap, st.leader)\n",
    "    x += gap + w\n",
    "  }\n",
    "  room\n",
    "}\n",
    "#let dg-tab(stops, lead, rtl, dflt) = context {\n",
    "  let (gap, by) = dg-tab-room(stops, lead, rtl, dflt, here())\n",
    "  if by == \"dots\" { box(width: gap, repeat(gap: 0.15em)[.]) } else if by == \"dashes\" { box(width: gap, repeat[-]) } else if by == \"line\" { box(width: gap, repeat[\\_]) } else { h(gap) }\n",
    "}\n",
);

/// What follows a tab: the room up to its stop, between its marks.
/// `dg-tab-here` is `dg-tab` with the paragraph's stops.
pub(super) const TAB_MARK: &str = "#metadata(\"t\")<dg-tb>#dg-tab-here()#metadata(none)<dg-te>";

/// Before a `.` of a paragraph with a decimal stop.
pub(super) const DECIMAL_MARK: &str = "#metadata(none)<dg-td>";

/// The end of a line of a paragraph with tabs. A mark that ends the line
/// would be placed at the start of the next one, so a box of no width
/// comes after it.
pub(super) const LINE_END_MARK: &str = "#metadata(\"z\")<dg-tb>#box(width: 0pt)";
