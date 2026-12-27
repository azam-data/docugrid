//! The numbers behind an inline sparkline (Phase 11): one row or column of
//! cells, named the way a Data Pill names one cell.

use crate::{CalcValue, CalcWorkbook, CellContext, is_pill_reference, structref};

/// Most cells one series may cover.
const MAX_SERIES_CELLS: i64 = 100_000;
/// Fewest numbers that make a series.
const MIN_NUMBERS: usize = 2;

impl CalcWorkbook {
    /// The numbers `reference` covers, in order: a table's column
    /// (`Loans[Principal]`), part of one row or column (`Summary!B2:M2`) or
    /// a named range. Empty cells, text and errors are skipped. `None`
    /// marks a broken reference: it does not resolve, covers more than one
    /// row and column, or holds fewer than two numbers.
    #[must_use]
    pub fn series(&self, reference: &str) -> Option<Vec<f64>> {
        if !is_pill_reference(reference) {
            return None;
        }
        // In no sheet or cell, so `[@Column]` ("this row") does not resolve.
        let nowhere = CellContext {
            sheet: "",
            row: 0,
            col: 0,
        };
        let cells = structref::rewrite(
            &format!("={}", reference.trim()),
            nowhere,
            |name: &str| self.table(name),
            self.tables(),
            &crate::SettingValues::default(),
        )
        .ok()?;
        let place = self.locate("", cells.trim_start_matches('='))?;
        let r = place.range;
        let (rows, cols) = (r.bottom - r.top + 1, r.right - r.left + 1);
        if rows.min(cols) != 1 || i64::from(rows.max(cols)) > MAX_SERIES_CELLS {
            return None;
        }
        let numbers: Vec<f64> = (r.top..=r.bottom)
            .flat_map(|row| (r.left..=r.right).map(move |col| (row, col)))
            .filter_map(|(row, col)| match self.value(&place.sheet, row, col) {
                Ok(CalcValue::Number(n)) if n.is_finite() => Some(n),
                _ => None,
            })
            .collect();
        (numbers.len() >= MIN_NUMBERS).then_some(numbers)
    }
}
