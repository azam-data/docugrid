//! Copy, cut and paste of cells inside Calc (Phase 11-1).
//!
//! A copy keeps each cell's formula as the user wrote it, its value and its
//! whole style, plus the shown text that other apps get. A paste writes them
//! back with the formulas' A1 references moved as Excel moves them (see
//! [`crate::moveref`]); a cut moves the cells instead, formulas unchanged,
//! and empties the place they came from. The copy is held by the caller
//! (the session), not on the system clipboard, which only carries the text.

use ironcalc_base::types::Style;
use serde::{Deserialize, Serialize};

use crate::edit::{CellRange, MAX_PASTE_CELLS};
use crate::moveref::{RefEnd, move_refs};
use crate::{CalcError, CalcValue, CalcWorkbook, CellInput, Result, engine};

/// What a paste writes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum PasteMode {
    /// Formulas (or values) and formatting.
    #[default]
    All,
    /// Formulas and values; the formatting there stays.
    Formulas,
    /// The calculated values only.
    Values,
    /// The formatting only.
    Formats,
}

#[derive(Debug, Clone)]
struct ClipCell {
    input: CellInput,
    value: CellInput,
    style: Style,
}

/// Cells copied or cut in Calc.
#[derive(Debug, Clone)]
pub struct CellClip {
    sheet: String,
    range: CellRange,
    cells: Vec<Vec<ClipCell>>,
    /// The merged cells wholly in `range`.
    merges: Vec<CellRange>,
    cut: bool,
    text: String,
}

impl CellClip {
    /// The shown text, tab-separated, one line per row, as Excel copies it.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Where the cells came from.
    #[must_use]
    pub fn source(&self) -> (&str, CellRange) {
        (&self.sheet, self.range)
    }
    /// Whether the cells were cut (a paste moves them).
    #[must_use]
    pub fn is_cut(&self) -> bool {
        self.cut
    }
}

impl CalcWorkbook {
    /// Copies (or, with `cut`, marks for moving) a range of cells. Nothing
    /// changes until the paste.
    ///
    /// # Errors
    /// Unknown sheet, a range off the sheet, or more than one paste takes.
    pub fn copy_cells(&self, sheet: &str, range: CellRange, cut: bool) -> Result<CellClip> {
        let range = range.check()?;
        if range.cells() > MAX_PASTE_CELLS {
            return Err(CalcError::Cell(format!(
                "copy at most {MAX_PASTE_CELLS} cells at a time"
            )));
        }
        let index = self.sheet_index(sheet)?;
        let mut cells = Vec::new();
        let mut lines = Vec::new();
        for row in range.top..=range.bottom {
            let mut line = Vec::new();
            let mut shown = Vec::new();
            for col in range.left..=range.right {
                let value = match self.value(sheet, row, col)? {
                    CalcValue::Empty => CellInput::Empty,
                    CalcValue::Number(n) => CellInput::Number(n),
                    CalcValue::Bool(b) => CellInput::Bool(b),
                    CalcValue::Text(t) | CalcValue::Error(t) => CellInput::Text(t),
                };
                line.push(ClipCell {
                    input: self.cell_input_at(sheet, index, row, col),
                    value,
                    style: self
                        .model
                        .get_style_for_cell(index, row, col)
                        .map_err(engine)?,
                });
                shown.push(self.formatted(sheet, row, col).unwrap_or_default());
            }
            cells.push(line);
            lines.push(shown.join("\t"));
        }
        Ok(CellClip {
            sheet: sheet.to_owned(),
            range,
            cells,
            merges: self.merges_in(index, range),
            cut,
            text: lines.join("\r\n"),
        })
    }

    /// Pastes copied cells with their top-left corner at (`top`, `left`);
    /// `transpose` turns rows into columns. A cut pastes everything as it
    /// was, takes the cells' current contents, and empties where they came
    /// from (but not where they land). Returns the range written.
    ///
    /// # Errors
    /// The paste would run off the sheet or over a table's column headings,
    /// the source sheet of a cut is gone, a cut is pasted in part or
    /// transposed, or a formula IronCalc cannot read.
    pub fn paste_cells(
        &mut self,
        clip: &CellClip,
        sheet: &str,
        top: i32,
        left: i32,
        mode: PasteMode,
        transpose: bool,
    ) -> Result<CellRange> {
        if clip.cut && (mode != PasteMode::All || transpose) {
            return Err(CalcError::Cell(
                "cut cells paste as they are; copy them to paste part of them or turn them".into(),
            ));
        }
        // A cut moves what the cells hold now, not when they were cut.
        let fresh;
        let clip = if clip.cut {
            fresh = self.copy_cells(&clip.sheet, clip.range, true)?;
            &fresh
        } else {
            clip
        };
        let rows = clip.cells.len();
        let cols = clip.cells.first().map_or(0, Vec::len);
        let (height, width) = if transpose {
            (cols, rows)
        } else {
            (rows, cols)
        };
        let size = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let target = CellRange {
            top,
            left,
            bottom: top.saturating_add(size(height)) - 1,
            right: left.saturating_add(size(width)) - 1,
        }
        .check()
        .map_err(|_| CalcError::Cell("the paste would run off the sheet".into()))?;
        let index = self.sheet_index(sheet)?;

        let looks = matches!(mode, PasteMode::All | PasteMode::Formats);
        // Each source cell with where it lands.
        let placed = clip.cells.iter().enumerate().flat_map(|(r, line)| {
            line.iter().enumerate().map(move |(c, cell)| {
                let (dr, dc) = if transpose { (c, r) } else { (r, c) };
                (size(r), size(c), top + size(dr), left + size(dc), cell)
            })
        });
        let mut inputs = vec![vec![CellInput::Empty; width]; height];
        let mut styles = Vec::new();
        for (r, c, row, col, cell) in placed {
            let (src_row, src_col) = (clip.range.top + r, clip.range.left + c);
            let input = match (mode, &cell.input) {
                (PasteMode::Values, _) => cell.value.clone(),
                (_, CellInput::Formula(f)) if !clip.cut => CellInput::Formula(move_refs(f, |e| {
                    moved(e, (src_row, src_col), (row, col), transpose)
                })),
                (_, input) => input.clone(),
            };
            let (i, j) = (usize::try_from(row - top), usize::try_from(col - left));
            if let (Ok(i), Ok(j)) = (i, j) {
                inputs[i][j] = input;
            }
            if looks {
                styles.push((row, col, cell.style.clone()));
            }
        }
        // Merged cells come with the formatting; those in the way are split.
        if clip.cut {
            let from = self.sheet_index(&clip.sheet)?;
            for m in &clip.merges {
                self.split_merges(from, *m)?;
            }
        }
        if looks {
            self.split_merges(index, target)?;
        }
        if mode != PasteMode::Formats {
            self.set_cells(sheet, top, left, inputs)?;
        }
        for (row, col, style) in styles {
            self.model
                .set_cell_style(index, row, col, &style)
                .map_err(engine)?;
        }
        if looks {
            for m in &clip.merges {
                self.add_merge(sheet, landed(*m, clip.range, target, transpose))?;
            }
        }
        if clip.cut {
            self.empty_cut_source(clip, sheet, target)?;
        }
        Ok(target)
    }

    /// Empties a cut's source cells, except those the paste wrote.
    fn empty_cut_source(
        &mut self,
        clip: &CellClip,
        pasted_on: &str,
        target: CellRange,
    ) -> Result<()> {
        let index = self.sheet_index(&clip.sheet)?;
        let blank = Style::default();
        for row in clip.range.top..=clip.range.bottom {
            for col in clip.range.left..=clip.range.right {
                if clip.sheet == pasted_on && target.contains(row, col) {
                    continue;
                }
                self.clear_range(&clip.sheet, CellRange::cell(row, col))?;
                self.model
                    .set_cell_style(index, row, col, &blank)
                    .map_err(engine)?;
            }
        }
        Ok(())
    }
}

/// Where a merged cell of the copied range lands.
fn landed(m: CellRange, from: CellRange, to: CellRange, transpose: bool) -> CellRange {
    let place = |row: i32, col: i32| {
        let (dr, dc) = (row - from.top, col - from.left);
        let (dr, dc) = if transpose { (dc, dr) } else { (dr, dc) };
        (to.top + dr, to.left + dc)
    };
    let (top, left) = place(m.top, m.left);
    let (bottom, right) = place(m.bottom, m.right);
    CellRange {
        top,
        left,
        bottom,
        right,
    }
}

/// Where a reference end in a formula copied from `from` to `to` points.
/// Parts with a `$` stay; the rest move by the same offset as the cell. A
/// transposed paste swaps the offsets of a fully relative cell reference,
/// so a formula pointing at its neighbour above points at its neighbour to
/// the left (Excel's paste with Transpose).
fn moved(e: RefEnd, from: (i32, i32), to: (i32, i32), transpose: bool) -> Option<RefEnd> {
    if transpose
        && !e.row_fixed
        && !e.col_fixed
        && let (Some(row), Some(col)) = (e.row, e.col)
    {
        let swapped = RefEnd {
            row: Some(to.0 + (col - from.1)),
            col: Some(to.1 + (row - from.0)),
            ..e
        };
        return swapped.shifted(0, 0);
    }
    e.shifted(to.0 - from.0, to.1 - from.1)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::edit::CellLook;
    use crate::{CellInput as I, FormatChange, TableSpec};

    fn num(b: &CalcWorkbook, r: i32, c: i32) -> f64 {
        match b.value("Sheet1", r, c).unwrap() {
            CalcValue::Number(n) => n,
            other => panic!("{other:?}"),
        }
    }

    /// A1=1, A2=2, B1==A1*10 (bold), B2==A2*10+$A$1.
    fn book() -> CalcWorkbook {
        let mut b = CalcWorkbook::new();
        b.set_cells(
            "Sheet1",
            1,
            1,
            vec![
                vec![I::Number(1.0), I::Formula("=A1*10".into())],
                vec![I::Number(2.0), I::Formula("=A2*10+$A$1".into())],
            ],
        )
        .unwrap();
        b.format_range("Sheet1", CellRange::cell(1, 2), &FormatChange::Bold(true))
            .unwrap();
        b.evaluate();
        b
    }

    fn range(top: i32, left: i32, bottom: i32, right: i32) -> CellRange {
        CellRange {
            top,
            left,
            bottom,
            right,
        }
    }

    #[test]
    fn copy_keeps_formulas_and_gives_shown_text() {
        let b = book();
        let clip = b.copy_cells("Sheet1", range(1, 1, 2, 2), false).unwrap();
        assert_eq!(clip.text(), "1\t10\r\n2\t21");
        assert!(!clip.is_cut());
    }

    #[test]
    fn paste_moves_relative_references_and_formatting() {
        let mut b = book();
        let clip = b.copy_cells("Sheet1", range(1, 1, 2, 2), false).unwrap();
        b.paste_cells(&clip, "Sheet1", 5, 3, PasteMode::All, false)
            .unwrap();
        b.evaluate();
        assert_eq!(b.formula("Sheet1", 5, 4), Some("=C5*10"));
        assert_eq!(b.formula("Sheet1", 6, 4), Some("=C6*10+$A$1"));
        assert!((num(&b, 6, 4) - 21.0).abs() < 1e-9);
        assert!(b.look("Sheet1", 5, 4).bold);
        // The copy stays where it was.
        assert_eq!(b.formula("Sheet1", 1, 2), Some("=A1*10"));
    }

    #[test]
    fn paste_modes() {
        let mut b = book();
        let clip = b.copy_cells("Sheet1", range(1, 2, 1, 2), false).unwrap();
        b.paste_cells(&clip, "Sheet1", 1, 5, PasteMode::Values, false)
            .unwrap();
        assert_eq!(b.formula("Sheet1", 1, 5), None);
        assert!((num(&b, 1, 5) - 10.0).abs() < 1e-9);
        assert_eq!(b.look("Sheet1", 1, 5), CellLook::default());

        b.paste_cells(&clip, "Sheet1", 2, 5, PasteMode::Formulas, false)
            .unwrap();
        assert_eq!(b.formula("Sheet1", 2, 5), Some("=D2*10"));
        assert!(!b.look("Sheet1", 2, 5).bold);

        b.set_cell("Sheet1", 3, 5, I::Number(7.0)).unwrap();
        b.paste_cells(&clip, "Sheet1", 3, 5, PasteMode::Formats, false)
            .unwrap();
        assert!(b.look("Sheet1", 3, 5).bold);
        assert!((num(&b, 3, 5) - 7.0).abs() < 1e-9);
    }

    #[test]
    fn transpose_turns_rows_into_columns() {
        let mut b = book();
        let clip = b.copy_cells("Sheet1", range(1, 1, 2, 2), false).unwrap();
        let to = b
            .paste_cells(&clip, "Sheet1", 4, 1, PasteMode::All, true)
            .unwrap();
        assert_eq!(to, range(4, 1, 5, 2));
        b.evaluate();
        // A1, A2 become A4, B4; B1 (=A1*10) becomes A5 pointing at A4.
        assert!((num(&b, 4, 2) - 2.0).abs() < 1e-9);
        assert_eq!(b.formula("Sheet1", 5, 1), Some("=A4*10"));
        assert_eq!(b.formula("Sheet1", 5, 2), Some("=B4*10+$A$1"));
        assert!((num(&b, 5, 2) - 21.0).abs() < 1e-9);
    }

    #[test]
    fn cut_moves_formulas_unchanged_and_empties_the_source() {
        let mut b = book();
        let clip = b.copy_cells("Sheet1", range(1, 2, 2, 2), true).unwrap();
        // Nothing changes until the paste.
        assert_eq!(b.formula("Sheet1", 1, 2), Some("=A1*10"));
        b.paste_cells(&clip, "Sheet1", 1, 4, PasteMode::All, false)
            .unwrap();
        b.evaluate();
        assert_eq!(b.formula("Sheet1", 1, 4), Some("=A1*10"));
        assert_eq!(b.formula("Sheet1", 2, 4), Some("=A2*10+$A$1"));
        assert!(b.look("Sheet1", 1, 4).bold);
        assert_eq!(b.formula("Sheet1", 1, 2), None);
        assert!(matches!(b.value("Sheet1", 1, 2).unwrap(), CalcValue::Empty));
        assert!(!b.look("Sheet1", 1, 2).bold);
        assert!(
            b.paste_cells(&clip, "Sheet1", 1, 6, PasteMode::Values, false)
                .is_err()
        );
    }

    #[test]
    fn cut_onto_an_overlapping_place_keeps_what_landed() {
        let mut b = book();
        let clip = b.copy_cells("Sheet1", range(1, 1, 2, 1), true).unwrap();
        b.paste_cells(&clip, "Sheet1", 2, 1, PasteMode::All, false)
            .unwrap();
        b.evaluate();
        assert!(matches!(b.value("Sheet1", 1, 1).unwrap(), CalcValue::Empty));
        assert!((num(&b, 2, 1) - 1.0).abs() < 1e-9);
        assert!((num(&b, 3, 1) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn structured_references_and_guards() {
        let mut b = CalcWorkbook::new();
        b.create_table(
            TableSpec {
                name: "Loans".into(),
                sheet: "Sheet1".into(),
                header_row: 1,
                left_col: 1,
                columns: vec!["Amount".into()],
            },
            vec![vec![I::Number(5.0)], vec![I::Number(6.0)]],
        )
        .unwrap();
        b.set_cell("Sheet1", 1, 4, I::Formula("=SUM(Loans[Amount])+A2".into()))
            .unwrap();
        let clip = b
            .copy_cells("Sheet1", CellRange::cell(1, 4), false)
            .unwrap();
        b.paste_cells(&clip, "Sheet1", 2, 4, PasteMode::All, false)
            .unwrap();
        assert_eq!(b.formula("Sheet1", 2, 4), Some("=SUM(Loans[Amount])+A3"));
        // A table's column headings can't be pasted over, and the sheet ends.
        assert!(
            b.paste_cells(&clip, "Sheet1", 1, 1, PasteMode::All, false)
                .is_err()
        );
        assert!(
            b.paste_cells(
                &clip,
                "Sheet1",
                crate::MAX_ROW + 1,
                1,
                PasteMode::All,
                false
            )
            .is_err()
        );
    }
}
