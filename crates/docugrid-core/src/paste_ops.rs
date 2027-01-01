//! Pasting into the report: the `paste` command of the window, `dgd` and
//! agents. What was copied is read and cleaned by `paste/`; its tables become
//! new Calc tables in the same undo step as the text that shows them.

use docugrid_ast::{
    AssetRef, Block, BlockContent, BlockId, Canvas, Command, FrameContent, Placement, TableLayout,
    TableLines, TextSlot, Transaction,
};
use docugrid_calc::{CellInput, CellRange, MergeChange, edit::MAX_PASTE_CELLS};
use docugrid_media::Size;
use docugrid_typeset::pcfonts::Embedding;

use super::chart_ops::{DOC_TABLES_SHEET, place_doc_table};
use super::find_ops::live_slot;
use super::picture_ops::{self, before_and_now};
use super::text_ops::{insert, place_for, unknown_block};
use super::{Result, Session};
use crate::host::Host;
use crate::ipc::{FindPlace, PageLook, PasteLook, PastedCell, PastedTable, Response};
use crate::paste::{self, Copied, CopiedPicture, CopiedTable, How, LeftOut, Part};
use crate::util::base64_decode;

/// Most digits a pasted number may have: more would lose some (an account
/// number, say), so it stays text.
const MAX_DIGITS: usize = 15;

const PT_PER_MM: f64 = 72.0 / 25.4;

/// What was copied, in each form that the other app gave it.
pub(super) struct Clip {
    pub html: Option<String>,
    pub text: Option<String>,
    pub rtf: Option<String>,
    pub picture_base64: Option<String>,
}

/// Where it goes: into a text, or as blocks of its own.
pub(super) struct PasteTo {
    pub at: Option<FindPlace>,
    pub after: Option<String>,
    pub under: Option<String>,
}

/// Where that is in the document.
enum Place {
    /// In the words of a block.
    Text {
        block: Box<Block>,
        slot: TextSlot,
        range: std::ops::Range<usize>,
    },
    /// In a section, before the block of this number.
    Between { section: usize, index: usize },
}

/// What didn't come in, in words.
fn left_out(left: &LeftOut) -> Vec<String> {
    let were = |n: usize, one: &str| match n {
        1 => format!("1 {one} was"),
        n => format!("{n} {one}s were"),
    };
    let mut out = Vec::new();
    if left.web > 0 {
        out.push(format!(
            "{} left out: DocuGrid never downloads from the web. Copy the picture itself and \
             paste it.",
            were(left.web, "picture")
        ));
    }
    if left.other > 0 {
        out.push(format!(
            "{} left out because the copy did not hold it in a usable form. Copy each one by \
             itself and paste it.",
            were(left.other, "picture")
        ));
    }
    if left.tables > 0 {
        out.push(format!(
            "{} too big for one paste and came in as text. Link the file in the Data panel \
             instead.",
            were(left.tables, "table")
        ));
    }
    out
}

/// Gives the pictures that Word's HTML only names their bytes, from the RTF
/// of the same copy. Only when both hold as many: otherwise a picture could
/// land in another's place.
fn take_rtf_pictures(pictures: &mut [CopiedPicture], rtf: Option<&str>) {
    let mut wanted: Vec<_> = pictures.iter_mut().filter(|p| p.bytes.is_none()).collect();
    let Some(rtf) = rtf.filter(|_| !wanted.is_empty()) else {
        return;
    };
    let found = paste::rtf_pictures(rtf);
    if found.len() == wanted.len() {
        for (picture, bytes) in wanted.iter_mut().zip(found) {
            picture.bytes = bytes;
        }
    }
}

/// `canvas` with `blocks` where it showed `old`.
fn shown_in_place(canvas: &Canvas, old: &BlockId, blocks: &[Block]) -> Canvas {
    let mut canvas = canvas.clone();
    for frame in canvas.pages.iter_mut().flat_map(|p| &mut p.frames) {
        if let FrameContent::Blocks { blocks: shown } = &mut frame.content
            && let Some(i) = shown.iter().position(|b| b == old)
        {
            shown.splice(i..=i, blocks.iter().map(|b| b.id.clone()));
        }
    }
    canvas
}

/// The width in points of the column that a picture's width is a part of.
fn column_pt(look: &PageLook) -> f64 {
    let text = (look.width_mm - look.margins.left - look.margins.right).max(10.0);
    text / f64::from(look.columns.max(1)) * PT_PER_MM
}

impl<H: Host> Session<H> {
    /// Puts what was copied in the document, as one undo step.
    pub(super) fn paste(
        &mut self,
        clip: &Clip,
        look: PasteLook,
        to: &PasteTo,
        coalesce: Option<String>,
    ) -> Result<Response> {
        let place = self.paste_place(to)?;
        let mut copied = self.read_clip(clip, look, &place)?;
        take_rtf_pictures(&mut copied.pictures, clip.rtf.as_deref());
        let master = match &place {
            Place::Text { block, .. } => {
                let doc = self.doc.document();
                doc.locate(&block.id).map_or(0, |(s, _)| s)
            }
            Place::Between { section, .. } => *section,
        };
        let column = self.section_column_pt(master);
        let names = self.free_table_names(copied.tables.len());
        let mut blocks = Vec::new();
        let mut added = Vec::new();
        for part in std::mem::take(&mut copied.parts) {
            let block = match part {
                Part::Block(block) => Some(block),
                Part::Inline(_) => None, // read_html has put it in a block
                Part::Table(i) => paste::block(BlockContent::Table {
                    table: names[i].clone(),
                    layout: TableLayout::FitMargin,
                    lines: TableLines::All,
                    caption: Vec::new(),
                }),
                Part::Picture(i) => {
                    let block = self.place_picture(&copied.pictures[i], column, &mut added);
                    copied.left.other += usize::from(block.is_none());
                    block
                }
            };
            blocks.extend(block);
        }
        let left_out = left_out(&copied.left);
        if blocks.is_empty() {
            let why = left_out.join(" ");
            return Err(if why.is_empty() {
                "There is nothing to paste.".into()
            } else {
                why
            });
        }
        let tables: Vec<PastedTable> = names
            .into_iter()
            .zip(copied.tables)
            .map(|(name, table)| {
                let CopiedTable {
                    header,
                    cells,
                    merges,
                } = table;
                PastedTable {
                    name,
                    cells,
                    header,
                    merges,
                }
            })
            .collect();
        let (commands, ids, end) = self.paste_commands(place, blocks)?;
        if tables.is_empty() {
            self.apply_edit(Transaction {
                label: "Paste".into(),
                commands,
                coalesce,
            })?;
        } else {
            self.edit_with_tables("Paste", commands, &tables)?;
        }
        let doc = self.doc.document();
        Ok(Response::Pasted {
            blocks: ids.iter().filter_map(|id| doc.block(id).cloned()).collect(),
            end,
            left_out,
            notes: picture_ops::told(&added).into_iter().collect(),
            state: self.state(),
        })
    }

    fn paste_place(&self, to: &PasteTo) -> Result<Place> {
        let doc = self.doc.document();
        let Some(at) = &to.at else {
            let (section, index) = place_for(doc, to.after.as_deref(), to.under.as_deref())?;
            return Ok(Place::Between { section, index });
        };
        if to.after.is_some() || to.under.is_some() {
            return Err("Give at, after or under: it goes to one place.".into());
        }
        let id = BlockId::new(at.block.trim()).ok();
        let block = id
            .and_then(|id| doc.block(&id))
            .ok_or_else(|| unknown_block(doc, &at.block))?;
        let found = self
            .text_match(at)
            .filter(|m| m.text.footnote.is_none() && block.text_at(&m.text.slot).is_some());
        let found =
            found.ok_or_else(|| format!("There is no text at that place in {}.", at.block))?;
        Ok(Place::Text {
            block: Box::new(block.clone()),
            slot: found.text.slot,
            range: at.start..at.end,
        })
    }

    /// What of the clip comes in, as `look` says.
    fn read_clip(&mut self, clip: &Clip, look: PasteLook, place: &Place) -> Result<Copied> {
        let filled = |s: &Option<String>| s.clone().filter(|s| !s.is_empty());
        let (html, text) = (filled(&clip.html), filled(&clip.text));
        let as_text = |text: &str| {
            let (marks, ends) = match place {
                Place::Text { block, slot, range } => (block.marks_at(slot, range.start), true),
                Place::Between { .. } => (docugrid_ast::Marks::default(), false),
            };
            Copied {
                parts: paste::read_text(text, &marks, ends),
                ..Copied::default()
            }
        };
        let picture = |clip: &Clip| -> Result<Option<Copied>> {
            let Some(data) = filled(&clip.picture_base64) else {
                return Ok(None);
            };
            let bytes = base64_decode(&data).ok_or("the picture is not valid base64")?;
            docugrid_media::check(&bytes).map_err(
                |_| "The picture could not be read. Save it as a PNG or JPEG file and use Insert > Image.",
            )?;
            Ok(Some(Copied {
                parts: vec![Part::Picture(0)],
                pictures: vec![CopiedPicture {
                    bytes: Some(bytes),
                    alt: String::new(),
                    width: None,
                }],
                ..Copied::default()
            }))
        };
        match look {
            PasteLook::Picture => picture(clip)?.ok_or_else(|| {
                "The app you copied from gave no picture of it. Paste it another way, or take a \
                 screenshot and paste that."
                    .into()
            }),
            PasteLook::Text => {
                let words = text.or_else(|| {
                    let how = How {
                        keep: false,
                        font: &|_| false,
                    };
                    Some(paste::read_html(&html?, &how).words())
                });
                words
                    .filter(|w| !w.trim().is_empty())
                    .map(|w| as_text(&w))
                    .ok_or_else(|| {
                        if clip.picture_base64.is_some() {
                            "What you copied is a picture, with no text in it.".into()
                        } else {
                            "There is nothing to paste.".into()
                        }
                    })
            }
            PasteLook::Keep | PasteLook::Match => {
                let Some(html) = html else {
                    if let Some(text) = text {
                        return Ok(as_text(&text));
                    }
                    return picture(clip)?.ok_or_else(|| "There is nothing to paste.".into());
                };
                let installed: Vec<String> = self
                    .installed()
                    .iter()
                    .filter(|f| f.embedding != Embedding::Never)
                    .map(|f| f.family.clone())
                    .collect();
                let has = |name: &str| {
                    docugrid_typeset::fonts::FAMILIES.contains(&name)
                        || installed.iter().any(|f| f == name)
                };
                let how = How {
                    keep: look == PasteLook::Keep,
                    font: &has,
                };
                let copied = paste::read_html(&html, &how);
                // A picture copied in a web browser: its HTML is only a link
                // to it.
                if copied.tables.is_empty()
                    && copied.words().trim().is_empty()
                    && let Some(picture) = picture(clip)?
                {
                    return Ok(picture);
                }
                Ok(copied)
            }
        }
    }

    /// The width of the text column in a section, in points.
    fn section_column_pt(&self, section: usize) -> f64 {
        let master = &self.doc.document().sections[section].master_page;
        let page = self.doc.theme.master_pages.get(master);
        page.map_or(0.0, |p| column_pt(&PageLook::from(p)))
    }

    fn free_table_names(&self, count: usize) -> Vec<String> {
        let calc = &self.doc.calc;
        let first = calc.next_table_name();
        let stem = first.trim_end_matches(|c: char| c.is_ascii_digit());
        let number: usize = first[stem.len()..].parse().unwrap_or(1);
        (number..)
            .map(|n| format!("{stem}{n}"))
            .filter(|name| calc.check_free_name(name, None).is_ok())
            .take(count)
            .collect()
    }

    /// Imports a picture and makes its block; `None` when it can't be. Its
    /// size, before and now, goes to `added`.
    fn place_picture(
        &mut self,
        picture: &CopiedPicture,
        column: f64,
        added: &mut Vec<(Size, Size)>,
    ) -> Option<Block> {
        let asset = self.import_picture(picture.bytes.as_ref()?, false).ok()?;
        added.push(before_and_now(&asset));
        let width = picture.width.filter(|_| column > 0.0).map(|px| {
            let percent = (px * 0.75 / column * 100.0).round().clamp(10.0, 100.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 10 to 100
            let percent = percent as u8;
            percent
        });
        paste::block(BlockContent::Image {
            asset: AssetRef::new(asset.name).ok()?,
            alt: picture.alt.clone(),
            crop: None,
            rotate: 0,
            border: None,
            width,
            place: Placement::Center,
            wrap: false,
            caption: Vec::new(),
        })
    }

    /// The commands that put `blocks` there, the IDs of what is then new or
    /// changed, and where it ends.
    fn paste_commands(
        &mut self,
        place: Place,
        mut blocks: Vec<Block>,
    ) -> Result<(Vec<Command>, Vec<BlockId>, Option<FindPlace>)> {
        let who = self.tracked_now();
        let doc = self.doc.document();
        let ids = |blocks: &[Block]| blocks.iter().map(|b| b.id.clone()).collect::<Vec<_>>();
        let (old, slot, range) = match place {
            Place::Between { section, index } => {
                if let Some(who) = &who {
                    blocks.iter_mut().for_each(|b| b.track_as_new(who));
                }
                let section = &doc.sections[section];
                let before = index.checked_sub(1).map(|i| section.blocks[i].id.as_str());
                let commands = insert(section, index, before, &blocks);
                return Ok((commands, ids(&blocks), None));
            }
            Place::Text { block, slot, range } => (block, slot, range),
        };
        let gone = || format!("There is no text at that place in {}.", old.id);
        let (s, b) = doc.locate(&old.id).ok_or_else(gone)?;
        let section = &doc.sections[s];
        let room = b + 1 == section.blocks.len();
        let made = old
            .splice(&slot, &range, blocks, room, who.as_ref())
            .map_err(|e| e.to_string())?
            .ok_or_else(gone)?;
        let mut commands = Vec::new();
        for (index, block) in (b..).zip(&made.blocks) {
            let block = block.clone();
            commands.push(if block.id == old.id {
                Command::ReplaceBlock { block }
            } else {
                Command::InsertBlock {
                    section: section.id.clone(),
                    index,
                    block,
                }
            });
        }
        if let Some(canvas) = section.canvas.as_ref().filter(|_| made.blocks.len() > 1) {
            commands.push(Command::SetCanvas {
                section: section.id.clone(),
                canvas: Some(shown_in_place(canvas, &old.id, &made.blocks)),
            });
        }
        let end = made.end.map(|(block, slot, at)| FindPlace {
            block: block.to_string(),
            slot: live_slot(&slot),
            footnote: None,
            start: at,
            end: at,
        });
        Ok((commands, ids(&made.blocks), end))
    }

    /// An edit whose blocks show new tables: both or neither, one undo step.
    pub(super) fn edit_with_tables(
        &mut self,
        label: &str,
        commands: Vec<Command>,
        tables: &[PastedTable],
    ) -> Result<()> {
        let count: usize = tables.iter().flat_map(|t| &t.cells).map(Vec::len).sum();
        if count > MAX_PASTE_CELLS {
            return Err(format!(
                "{count} cells is more than one paste takes ({MAX_PASTE_CELLS})"
            ));
        }
        if tables.iter().any(|t| t.cells.iter().all(Vec::is_empty)) {
            return Err("there is nothing to put in the table".into());
        }
        self.calc_and_document_change(label, commands, |c| {
            for t in tables {
                let cells: Vec<Vec<Parsed>> = t
                    .cells
                    .iter()
                    .enumerate()
                    .map(|(r, row)| row.iter().map(|c| parse(c, t.header && r == 0)).collect())
                    .collect();
                let inputs = cells
                    .iter()
                    .map(|row| row.iter().map(|p| p.input.clone()).collect())
                    .collect();
                let top = place_doc_table(c, t.name.trim(), inputs, t.header)?;
                // Without column names of its own, the cells moved down one.
                let first = if t.header { top } else { top + 1 };
                for (row, parsed) in (first..).zip(&cells) {
                    for (col, p) in (1..).zip(parsed) {
                        if !p.cell.look.is_plain() || p.format.is_some() {
                            let format = p.format.as_deref();
                            c.set_look(DOC_TABLES_SHEET, row, col, &p.cell.look, format)?;
                        }
                    }
                }
                for m in &t.merges {
                    let range = CellRange {
                        top: m.top.saturating_add(first - 1),
                        bottom: m.bottom.saturating_add(first - 1),
                        ..*m
                    };
                    // Names with data, say, can't be one cell here.
                    let _ = c.merge_range(DOC_TABLES_SHEET, range, MergeChange::Merge);
                }
            }
            Ok(())
        })
    }
}

/// A pasted cell: what goes in, and the number format that shows it as it
/// was.
struct Parsed<'a> {
    cell: &'a PastedCell,
    input: CellInput,
    format: Option<String>,
}

fn parse(cell: &PastedCell, name: bool) -> Parsed<'_> {
    let text: String = cell
        .text
        .chars()
        .map(|c| if c == '\u{a0}' { ' ' } else { c })
        .collect();
    let text = text.trim();
    let (input, format) = match number(text) {
        _ if text.is_empty() => (CellInput::Empty, None),
        // Column names are text, "2025" too.
        _ if name => (CellInput::Text(text.to_owned()), None),
        Some((n, format)) => (CellInput::Number(n), format),
        None if text == "TRUE" || text == "FALSE" => (CellInput::Bool(text == "TRUE"), None),
        None => (CellInput::Text(text.to_owned()), None),
    };
    Parsed {
        cell,
        input,
        format,
    }
}

/// The number a cell's shown text stands for, with the number format that
/// shows it that way (`None` for the general format). Only plain numbers:
/// a minus or accounting brackets, digits with commas between them, a
/// decimal point, a percent sign. A code with leading zeros or more digits
/// than a number can hold is not one.
fn number(text: &str) -> Option<(f64, Option<String>)> {
    let bracketed = text.strip_prefix('(').and_then(|t| t.strip_suffix(')'));
    let signed = text
        .strip_prefix('-')
        .or_else(|| text.strip_prefix('\u{2212}'));
    let body = bracketed.or(signed).unwrap_or(text).trim();
    let percent = body.strip_suffix('%').map(str::trim_end);
    let body = percent.unwrap_or(body);
    let (whole, decimals) = body.split_once('.').unwrap_or((body, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !digits(decimals) || (body.contains('.') && decimals.is_empty()) {
        return None;
    }
    let groups: Vec<&str> = whole.split(',').collect();
    let grouped = groups.len() > 1;
    // 1,234,567 or, as in Bangladesh, 12,34,567.
    let good_groups = groups.iter().enumerate().all(|(i, g)| {
        let len = g.len();
        digits(g)
            && match (i, i + 1 == groups.len()) {
                (0, last) => last || (1..=3).contains(&len),
                (_, true) => len == 3,
                _ => len == 2 || len == 3,
            }
    });
    let plain: String = groups.concat();
    if !good_groups
        || plain.is_empty()
        || (plain.len() > 1 && plain.starts_with('0'))
        || plain.len() + decimals.len() > MAX_DIGITS
    {
        return None;
    }
    let mut n: f64 = format!("{plain}.{decimals}0").parse().ok()?;
    if percent.is_some() {
        n /= 100.0;
    }
    if (bracketed.is_some() || signed.is_some()) && n != 0.0 {
        n = -n;
    }
    let mut format = if grouped { "#,##0" } else { "0" }.to_owned();
    if !decimals.is_empty() {
        format.push('.');
        format.extend(std::iter::repeat_n('0', decimals.len()));
    }
    if percent.is_some() {
        format.push('%');
    }
    if bracketed.is_some() {
        format = format!("{format};({format})");
    }
    // The general format shows a very long whole number as 1.2E+11.
    let general = format == "0" && plain.len() <= 10;
    Some((n, (!general).then_some(format)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_how_they_looked() {
        for (text, n, format) in [
            ("12", 12.0, None),
            ("0", 0.0, None),
            ("-3.50", -3.5, Some("0.00")),
            ("\u{2212}7", -7.0, None),
            ("1,234,567.8", 1_234_567.8, Some("#,##0.0")),
            ("12,34,567", 1_234_567.0, Some("#,##0")),
            ("(1,200)", -1200.0, Some("#,##0;(#,##0)")),
            ("12.5%", 0.125, Some("0.0%")),
            ("0.25", 0.25, Some("0.00")),
            ("123456789012", 123_456_789_012.0, Some("0")),
        ] {
            assert_eq!(number(text), Some((n, format.map(str::to_owned))), "{text}");
        }
    }

    #[test]
    fn codes_dates_and_formulas_are_not_numbers() {
        for text in [
            "",
            "-",
            "007",
            "1,23",
            "1,2345",
            ",123",
            "1.",
            ".5",
            "1e5",
            "+5",
            "01-Jan-2026",
            "1234567890123456",
            "=1+1",
            "Tk 5",
            "NaN",
            "%",
            "()",
            "১২",
        ] {
            assert_eq!(number(text), None, "{text}");
        }
    }
}
