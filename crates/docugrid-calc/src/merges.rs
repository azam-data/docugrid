//! Merged cells (Phase WP, session 10).
//!
//! IronCalc keeps a sheet's merged cells, moves them with inserted and
//! deleted rows and columns, and reads and writes them in `.xlsx`. Its rule
//! holds here too: the first (top left) cell of a merge has the content, the
//! cells it covers have none. This module adds what tables need:
//!
//! - A merge lies wholly in a table's column names, wholly in its data, or
//!   wholly outside it ([`CalcWorkbook::tidy_merges`] undoes any other), so
//!   the header row of a report's table stays a row of its own.
//! - Merged column names keep their names in the table's geometry, for
//!   formulas; the sheet shows the first ([`CalcWorkbook::write_headings`]).

use ironcalc_base::expressions::types::Area;
use ironcalc_base::types::MergedCell;
use serde::{Deserialize, Serialize};

use crate::edit::{CellRange, FormatChange, MAX_PASTE_CELLS};
use crate::{
    CalcError, CalcWorkbook, CellAddress, CellInput, Result, TableGeometry, engine, table_bounds,
};

/// What to do with the cells of a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MergeChange {
    /// One cell of all of them.
    Merge,
    /// The same, with its text in the centre.
    Center,
    /// One cell of each row.
    Across,
    /// Every merged cell in the range is split again.
    Unmerge,
}

impl From<&MergedCell> for CellRange {
    fn from(m: &MergedCell) -> Self {
        Self {
            top: m.row,
            left: m.column,
            bottom: m.last_row(),
            right: m.last_column(),
        }
    }
}

fn merged(r: CellRange) -> MergedCell {
    MergedCell {
        row: r.top,
        column: r.left,
        width: r.right - r.left + 1,
        height: r.bottom - r.top + 1,
    }
}

/// Whether a merge may stay where it is, as far as table `t` goes.
fn fits(t: &TableGeometry, r: CellRange) -> bool {
    let (top, bottom, left, right) = table_bounds(t);
    let table = CellRange {
        top,
        left,
        bottom,
        right,
    };
    if !table.touches(r) {
        return true;
    }
    let names = r.top == top && r.bottom == top;
    let totals = t.totals && r.top == bottom;
    let data = r.top > top && (r.bottom < bottom || !t.totals);
    r.left >= left && r.right <= right && r.bottom <= bottom && (names || totals || data)
}

impl CalcWorkbook {
    fn merged_cells(&self, index: u32) -> &[MergedCell] {
        self.model.get_merged_cells(index).unwrap_or_default()
    }

    fn merged_cells_mut(&mut self, index: u32) -> Result<&mut Vec<MergedCell>> {
        let sheet = self.model.workbook.worksheet_mut(index).map_err(engine)?;
        Ok(&mut sheet.merged_cells)
    }

    /// The merged cells of a sheet.
    #[must_use]
    pub fn merges(&self, sheet: &str) -> Vec<CellRange> {
        self.sheet_index(sheet).map_or_else(
            |_| Vec::new(),
            |i| self.merged_cells(i).iter().map(CellRange::from).collect(),
        )
    }

    /// Whether a cell is under a merged cell, which is not its first cell.
    pub(crate) fn is_covered(&self, index: u32, row: i32, col: i32) -> bool {
        self.merged_cells(index)
            .iter()
            .any(|m| m.contains(row, col) && (m.row, m.column) != (row, col))
    }

    /// `range`, larger where a merged cell sticks out of it.
    fn with_whole_merges(&self, index: u32, mut range: CellRange) -> CellRange {
        loop {
            let before = range;
            for m in self.merged_cells(index).iter().map(CellRange::from) {
                if m.touches(range) {
                    range = CellRange {
                        top: range.top.min(m.top),
                        left: range.left.min(m.left),
                        bottom: range.bottom.max(m.bottom),
                        right: range.right.max(m.right),
                    };
                }
            }
            if range == before {
                return range;
            }
        }
    }

    /// Merges the cells of a range or splits them. Merged cells keep the
    /// first content among them, with its look; the number of cells whose
    /// content went is given back.
    ///
    /// # Errors
    /// Unknown sheet, one cell, too many cells, or a merge that would cross
    /// the edge of a table or its column names.
    pub fn merge_range(
        &mut self,
        sheet: &str,
        range: CellRange,
        change: MergeChange,
    ) -> Result<usize> {
        let index = self.sheet_index(sheet)?;
        let range = self.with_whole_merges(index, range.check()?);
        if change == MergeChange::Unmerge {
            self.split_merges(index, range)?;
            self.write_headings(sheet)?;
            return Ok(0);
        }
        if range.cells() > MAX_PASTE_CELLS {
            return Err(CalcError::Cell(format!(
                "merge at most {MAX_PASTE_CELLS} cells at a time"
            )));
        }
        let parts: Vec<CellRange> = if change == MergeChange::Across {
            (range.top..=range.bottom)
                .map(|row| CellRange {
                    top: row,
                    bottom: row,
                    ..range
                })
                .collect()
        } else {
            vec![range]
        };
        if parts.iter().any(|p| p.cells() < 2) {
            return Err(CalcError::Cell(
                "select two or more cells to merge, side by side to merge across".into(),
            ));
        }
        for part in &parts {
            self.check_place(sheet, *part)?;
        }
        // Nothing is refused from here on.
        self.split_merges(index, range)?;
        self.write_headings(sheet)?;
        let mut dropped = 0;
        for part in parts {
            dropped += self.merge_one(sheet, index, part)?;
        }
        if change == MergeChange::Center {
            self.format_range(sheet, range, &FormatChange::Align("center".into()))?;
        }
        Ok(dropped)
    }

    fn check_place(&self, sheet: &str, range: CellRange) -> Result<()> {
        match self.tables().find(|t| t.sheet == sheet && !fits(t, range)) {
            Some(t) => Err(CalcError::Table(format!(
                "{} crosses the edge or the column names of table {}; merge its names, its rows or the cells round it on their own",
                range.a1(),
                t.name
            ))),
            None => Ok(()),
        }
    }

    fn merge_one(&mut self, sheet: &str, index: u32, range: CellRange) -> Result<usize> {
        let names = self
            .tables()
            .any(|t| t.sheet == sheet && t.header_row == range.top && !range_outside(t, range));
        let filled: Vec<(i32, i32)> = range
            .positions()
            .filter(|&(r, c)| self.cell_input_at(sheet, index, r, c) != CellInput::Empty)
            .collect();
        let outline = self.outline(index, range)?;
        let first = (range.top, range.left);
        if let Some(&from) = filled.first().filter(|&&from| from != first) {
            let input = self.cell_input_at(sheet, index, from.0, from.1);
            let style = self
                .model
                .get_style_for_cell(index, from.0, from.1)
                .map_err(engine)?;
            self.set_cell(sheet, first.0, first.1, input)?;
            self.model
                .set_cell_style(index, first.0, first.1, &style)
                .map_err(engine)?;
        }
        for &(row, col) in filled.iter().filter(|&&at| at != first) {
            self.empty_cell(sheet, index, row, col)?;
        }
        let area = Area {
            sheet: index,
            row: range.top,
            column: range.left,
            width: range.right - range.left + 1,
            height: range.bottom - range.top + 1,
        };
        self.model.merge_cells(&area).map_err(engine)?;
        for (row, col, border) in outline {
            let mut style = self
                .model
                .get_style_for_cell(index, row, col)
                .map_err(engine)?;
            style.border = border;
            self.model
                .set_cell_style(index, row, col, &style)
                .map_err(engine)?;
        }
        // Column names aren't lost: the table still has them.
        Ok(if names {
            0
        } else {
            filled.len().saturating_sub(1)
        })
    }

    /// The lines round a range, by cell: IronCalc would give the merged cell
    /// those of its first cell alone.
    fn outline(
        &self,
        index: u32,
        range: CellRange,
    ) -> Result<Vec<(i32, i32, ironcalc_base::types::Border)>> {
        let mut out = Vec::new();
        for (row, col) in range.positions() {
            let mut border = self
                .model
                .get_style_for_cell(index, row, col)
                .map_err(engine)?
                .border;
            if row != range.top {
                border.top = None;
            }
            if row != range.bottom {
                border.bottom = None;
            }
            if col != range.left {
                border.left = None;
            }
            if col != range.right {
                border.right = None;
            }
            out.push((row, col, border));
        }
        Ok(out)
    }

    fn empty_cell(&mut self, sheet: &str, index: u32, row: i32, col: i32) -> Result<()> {
        let addr = CellAddress {
            sheet: sheet.to_owned(),
            row,
            col,
        };
        self.formulas.remove(&addr);
        self.broken.remove(&addr);
        self.write_raw(index, row, col, &CellInput::Empty)
    }

    /// Adds a merge whose covered cells are empty already (a paste).
    pub(crate) fn add_merge(&mut self, sheet: &str, range: CellRange) -> Result<()> {
        self.check_place(sheet, range)?;
        let index = self.sheet_index(sheet)?;
        self.merged_cells_mut(index)?.push(merged(range));
        Ok(())
    }

    /// The merged cells that lie wholly in a range.
    pub(crate) fn merges_in(&self, index: u32, range: CellRange) -> Vec<CellRange> {
        self.merged_cells(index)
            .iter()
            .map(CellRange::from)
            .filter(|m| range.holds(*m))
            .collect()
    }

    /// Splits the merged cells that touch a range.
    pub(crate) fn split_merges(&mut self, index: u32, range: CellRange) -> Result<()> {
        self.merged_cells_mut(index)?
            .retain(|m| !range.touches(m.into()));
        Ok(())
    }

    /// Splits the merged cells that new data rows of table `t` write under,
    /// and those that reach into its rows that go (down to `old_last`).
    pub(crate) fn split_for_rows(
        &mut self,
        index: u32,
        t: &TableGeometry,
        old_last: i32,
        rows: &[Vec<CellInput>],
    ) -> Result<()> {
        let new_last = t.header_row + i32::try_from(rows.len()).unwrap_or(i32::MAX);
        let filled = |row: i32, col: i32| {
            let at = |n: i32| usize::try_from(n).ok();
            at(row - t.header_row - 1)
                .and_then(|r| rows.get(r))
                .zip(at(col - t.left_col))
                .and_then(|(line, c)| line.get(c))
                .is_some_and(|v| *v != CellInput::Empty)
        };
        let gone = CellRange {
            top: new_last + 1,
            left: t.left_col,
            bottom: old_last,
            right: table_bounds(t).3,
        };
        self.merged_cells_mut(index)?.retain(|m| {
            let r = CellRange::from(m);
            let goes = gone.top <= gone.bottom && r.touches(gone);
            !goes
                && !r
                    .positions()
                    .any(|(row, col)| (row, col) != (m.row, m.column) && filled(row, col))
        });
        Ok(())
    }

    /// Splits the merged cells of a sheet that cross the edge of a table or
    /// its column names, after a table was made or changed its size.
    pub(crate) fn tidy_merges(&mut self, sheet: &str) -> Result<()> {
        let index = self.sheet_index(sheet)?;
        let tables: Vec<TableGeometry> = self
            .tables()
            .filter(|t| t.sheet == sheet)
            .cloned()
            .collect();
        self.merged_cells_mut(index)?
            .retain(|m| tables.iter().all(|t| fits(t, m.into())));
        self.write_headings(sheet)
    }

    /// Writes the column names of a sheet's tables in their cells, but for
    /// those under a merged cell.
    pub(crate) fn write_headings(&mut self, sheet: &str) -> Result<()> {
        let index = self.sheet_index(sheet)?;
        let mut names = Vec::new();
        for t in self.tables().filter(|t| t.sheet == sheet) {
            for (col, name) in (t.left_col..).zip(&t.columns) {
                if !self.is_covered(index, t.header_row, col)
                    && self.formatted(sheet, t.header_row, col).ok().as_ref() != Some(name)
                {
                    names.push((t.header_row, col, name.clone()));
                }
            }
        }
        for (row, col, name) in names {
            self.model
                .update_cell_with_text(index, row, col, &name)
                .map_err(engine)?;
        }
        Ok(())
    }

    /// Before lines `from..=to` (rows, or columns) are deleted: what a merged
    /// cell holds moves to its first cell that stays.
    pub(crate) fn keep_merged_content(
        &mut self,
        sheet: &str,
        columns: bool,
        from: i32,
        to: i32,
    ) -> Result<()> {
        let index = self.sheet_index(sheet)?;
        let cut: Vec<CellRange> = self
            .merges(sheet)
            .into_iter()
            .filter(|m| {
                let (first, last) = if columns {
                    (m.left, m.right)
                } else {
                    (m.top, m.bottom)
                };
                (from..=to).contains(&first) && last > to
            })
            .collect();
        for m in cut {
            let mut rest = m;
            if columns {
                rest.left = to + 1;
            } else {
                rest.top = to + 1;
            }
            let input = self.cell_input_at(sheet, index, m.top, m.left);
            self.merged_cells_mut(index)?
                .retain(|x| CellRange::from(x) != m);
            self.empty_cell(sheet, index, m.top, m.left)?;
            self.set_cell(sheet, rest.top, rest.left, input)?;
            if rest.cells() > 1 {
                self.merged_cells_mut(index)?.push(merged(rest));
            }
        }
        Ok(())
    }
}

fn range_outside(t: &TableGeometry, r: CellRange) -> bool {
    let (_, _, left, right) = table_bounds(t);
    r.right < left || r.left > right
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::{
        BorderChange, BorderEdges, CalcValue, CellEdge, CellInput as I, PasteMode, TableSpec,
    };

    const S: &str = "Sheet1";

    fn range(top: i32, left: i32, bottom: i32, right: i32) -> CellRange {
        CellRange {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Table T at B2:D5 (names in row 2), with numbers in its last columns.
    fn book() -> CalcWorkbook {
        let mut b = CalcWorkbook::new();
        let row = |n: f64| vec![I::Text(format!("r{n}")), I::Number(n), I::Number(n * 10.0)];
        b.create_table(
            TableSpec {
                name: "T".into(),
                sheet: S.into(),
                header_row: 2,
                left_col: 2,
                columns: vec!["Item".into(), "Old".into(), "New".into()],
            },
            vec![row(1.0), row(2.0), row(3.0)],
        )
        .unwrap();
        b.evaluate();
        b
    }

    fn text(b: &CalcWorkbook, r: i32, c: i32) -> String {
        b.formatted(S, r, c).unwrap()
    }

    #[test]
    fn merging_keeps_the_first_content_and_counts_the_rest() {
        let mut b = CalcWorkbook::new();
        b.set_cell(S, 1, 2, I::Text("Total".into())).unwrap();
        b.set_cell(S, 2, 1, I::Formula("=1+1".into())).unwrap();
        let box_line = FormatChange::Border(BorderChange {
            edges: BorderEdges::Outside,
            line: Some(CellEdge::default()),
        });
        b.format_range(S, range(1, 1, 2, 2), &box_line).unwrap();
        assert_eq!(
            b.merge_range(S, range(1, 1, 2, 2), MergeChange::Center)
                .unwrap(),
            1
        );
        assert_eq!(text(&b, 1, 1), "Total");
        assert_eq!(b.look(S, 1, 1).align.as_deref(), Some("center"));
        assert!(b.formula(S, 2, 1).is_none());
        // The box round the cells stays round the merged cell.
        let corner = b.look(S, 2, 2).borders.unwrap();
        assert!(corner.bottom.is_some() && corner.right.is_some());
        assert!(corner.top.is_none() && corner.left.is_none());
        // Nothing can be typed under it; clearing it all is fine.
        assert!(b.set_cell(S, 2, 2, I::Number(1.0)).is_err());
        assert!(b.set_cell(S, 2, 2, I::Formula("=1".into())).is_err());
        assert!(b.formula(S, 2, 2).is_none());
        b.clear_range(S, range(1, 1, 2, 2)).unwrap();
        assert_eq!(b.value(S, 1, 1).unwrap(), CalcValue::Empty);
        // Part of it is enough to split it.
        b.merge_range(S, CellRange::cell(2, 2), MergeChange::Unmerge)
            .unwrap();
        assert!(b.merges(S).is_empty());
        assert!(
            b.merge_range(S, CellRange::cell(2, 2), MergeChange::Merge)
                .is_err()
        );
    }

    #[test]
    fn across_and_the_file() {
        let mut b = book();
        b.merge_range(S, range(8, 1, 10, 3), MergeChange::Across)
            .unwrap();
        b.merge_range(S, range(3, 3, 4, 3), MergeChange::Merge)
            .unwrap();
        b.merge_range(S, range(2, 3, 2, 4), MergeChange::Merge)
            .unwrap();
        let mut back = CalcWorkbook::from_xlsx(&b.to_xlsx().unwrap()).unwrap();
        assert_eq!(back.merges(S), b.merges(S));
        assert_eq!(back.merges(S).len(), 5);
        assert_eq!(
            (text(&back, 2, 3).as_str(), text(&back, 2, 4).as_str()),
            ("Old", "")
        );
        // The name under the merge still works, and shows again when split.
        assert_eq!(back.column_numbers("T", "New").unwrap().len(), 3);
        back.merge_range(S, range(2, 1, 2, 9), MergeChange::Unmerge)
            .unwrap();
        assert_eq!(text(&back, 2, 4), "New");
        let snap = b.snapshot();
        b.merge_range(S, range(1, 1, 20, 9), MergeChange::Unmerge)
            .unwrap();
        b.restore(&snap).unwrap();
        assert_eq!(b.merges(S).len(), 5);
    }

    #[test]
    fn a_merge_stays_in_one_part_of_a_table() {
        let mut b = book();
        for bad in [range(2, 2, 3, 2), range(3, 1, 3, 2), range(5, 2, 6, 2)] {
            assert!(
                b.merge_range(S, bad, MergeChange::Merge).is_err(),
                "{bad:?}"
            );
        }
        assert!(b.merges(S).is_empty());
        // A table made over merged cells, or grown over them, splits them.
        b.merge_range(S, range(6, 2, 7, 2), MergeChange::Merge)
            .unwrap();
        b.resize_table("T", 4, 3).unwrap();
        assert!(b.merges(S).is_empty());
        b.merge_range(S, range(10, 1, 11, 2), MergeChange::Merge)
            .unwrap();
        b.create_blank_table(S, 10, 1, "U", 2, 2).unwrap();
        assert!(b.merges(S).is_empty());
        assert_eq!(text(&b, 10, 2), "Column2");
    }

    #[test]
    fn new_rows_split_only_the_merges_they_write_under() {
        let mut b = book();
        b.merge_range(S, range(3, 3, 3, 4), MergeChange::Merge)
            .unwrap();
        b.merge_range(S, range(4, 3, 4, 4), MergeChange::Merge)
            .unwrap();
        let row = |last| vec![I::Text("x".into()), I::Number(1.0), last];
        b.set_table_rows("T", vec![row(I::Empty), row(I::Number(2.0))])
            .unwrap();
        assert_eq!(b.merges(S), vec![range(3, 3, 3, 4)]);
        assert_eq!(text(&b, 4, 4), "2");
        b.set_table_rows("T", Vec::new()).unwrap();
        assert!(b.merges(S).is_empty());
    }

    #[test]
    fn rows_and_columns_come_and_go() {
        let mut b = book();
        b.merge_range(S, range(3, 2, 4, 2), MergeChange::Merge)
            .unwrap();
        b.merge_range(S, range(2, 3, 2, 4), MergeChange::Merge)
            .unwrap();
        b.insert_table_rows("T", 2, 1).unwrap();
        assert!(b.merges(S).contains(&range(3, 2, 5, 2)));
        // The first row goes; the merged text stays.
        b.delete_table_rows("T", 1, 1).unwrap();
        assert!(b.merges(S).contains(&range(3, 2, 4, 2)));
        assert_eq!(text(&b, 3, 2), "r1");
        // A column inside the merged names, then the first of them.
        b.insert_table_columns("T", 2, 1).unwrap();
        assert!(b.merges(S).contains(&range(2, 3, 2, 5)));
        assert_eq!(text(&b, 2, 4), "");
        b.delete_table_columns("T", 1, 1).unwrap();
        assert_eq!(b.table("T").unwrap().columns, ["Item", "Column4", "New"]);
        assert_eq!(
            (text(&b, 2, 3), text(&b, 2, 4)),
            ("Column4".into(), String::new())
        );
    }

    #[test]
    fn copies_carry_merges() {
        let mut b = CalcWorkbook::new();
        b.set_cell(S, 1, 1, I::Text("a".into())).unwrap();
        b.merge_range(S, range(1, 1, 1, 3), MergeChange::Merge)
            .unwrap();
        b.merge_range(S, range(5, 2, 6, 3), MergeChange::Merge)
            .unwrap();
        let clip = b.copy_cells(S, range(1, 1, 1, 3), false).unwrap();
        b.paste_cells(&clip, S, 5, 1, PasteMode::All, false)
            .unwrap();
        b.paste_cells(&clip, S, 8, 1, PasteMode::All, true).unwrap();
        assert_eq!(
            b.merges(S),
            vec![range(1, 1, 1, 3), range(5, 1, 5, 3), range(8, 1, 10, 1)]
        );
        let cut = b.copy_cells(S, range(1, 1, 1, 3), true).unwrap();
        b.paste_cells(&cut, S, 1, 2, PasteMode::All, false).unwrap();
        assert!(b.merges(S).contains(&range(1, 2, 1, 4)));
        assert_eq!(b.merges(S).len(), 3);
        assert_eq!(
            (text(&b, 1, 1), text(&b, 1, 2)),
            (String::new(), "a".into())
        );
    }
}
