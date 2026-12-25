//! Pasting into the report (Phase 11): pictures given as bytes, and tables
//! that become new Calc tables in the same undo step as the edit that shows
//! them. The UI has already reduced what was on the clipboard to text,
//! looks and picture bytes; everything is checked again here.

use docugrid_ast::Command;
use docugrid_calc::{CellInput, CellRange, MergeChange, edit::MAX_PASTE_CELLS};

use super::chart_ops::{DOC_TABLES_SHEET, place_doc_table};
use super::{Result, Session};
use crate::host::Host;
use crate::ipc::{PastedCell, PastedTable, Response};
use crate::util::base64_decode;

/// Most digits a pasted number may have: more would lose some (an account
/// number, say), so it stays text.
const MAX_DIGITS: usize = 15;

impl<H: Host> Session<H> {
    /// Imports a picture sent as base64.
    pub(super) fn add_image(&mut self, data_base64: &str) -> Result<Response> {
        let bytes = base64_decode(data_base64).ok_or("the picture is not valid base64")?;
        self.import_image(&bytes)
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
