//! Calc editing (Phase 4b-2): undo snapshots, batched typing and paste,
//! sheet, table and named-cell management, rows and columns, freeze panes
//! and cell formats.
//!
//! Every change here keeps DocuGrid's own state (tables, source formulas,
//! broken references) in step with IronCalc's model. A rename updates every
//! source formula as well; the document side is updated by the session.

use std::collections::{BTreeMap, BTreeSet};

use ironcalc_base::Model;
use ironcalc_base::types::{Color, HorizontalAlignment, Style};
use serde::{Deserialize, Serialize};

use crate::borders::{BorderChange, CellBorders, borders_of, set_borders, vertical, vertical_word};
use crate::moveref::{Axis, shift_refs};
use crate::structref::{self, Rename, RewriteError, TableGeometry};
use crate::{
    CalcError, CalcValue, CalcWorkbook, CellAddress, CellInput, MAX_CALC_ROWS, MAX_COLUMN, MAX_ROW,
    MAX_TABLE_COLUMNS, META_SHEET, SCRATCH_SHEET, TableSpec, engine, looks_like_cell,
    looks_like_r1c1, table_bounds,
};

type Result<T> = std::result::Result<T, CalcError>;

/// Most cells one paste or typed batch may change.
pub const MAX_PASTE_CELLS: usize = 10_000;
/// Most cells one format change may touch.
pub const MAX_STYLE_CELLS: usize = 200_000;
/// Longest table or cell name.
pub const MAX_NAME_CHARS: usize = 64;
/// Most rows or columns inserted or deleted at once.
pub const MAX_INSERT: i32 = 10_000;
/// A blank table's size limits.
pub const MAX_BLANK_COLUMNS: i32 = 50;
/// A blank table's size limits.
pub const MAX_BLANK_ROWS: i32 = 1_000;

/// A copy of the whole workbook, for undo.
#[derive(Clone, PartialEq)]
pub struct CalcSnapshot {
    model: Vec<u8>,
    tables: BTreeMap<String, TableGeometry>,
    formulas: BTreeMap<CellAddress, String>,
    broken: BTreeMap<CellAddress, RewriteError>,
}

impl CalcSnapshot {
    /// Rough memory use in bytes.
    #[must_use]
    pub fn size(&self) -> usize {
        self.model.len()
            + self
                .formulas
                .iter()
                .map(|(a, f)| a.sheet.len() + f.len() + 16)
                .sum::<usize>()
            + self.tables.len() * 256
    }
}

impl std::fmt::Debug for CalcSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CalcSnapshot")
            .field("bytes", &self.size())
            .finish_non_exhaustive()
    }
}

/// A rectangle of cells (1-based, inclusive).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CellRange {
    /// First row.
    pub top: i32,
    /// First column.
    pub left: i32,
    /// Last row.
    pub bottom: i32,
    /// Last column.
    pub right: i32,
}

impl CellRange {
    /// One cell.
    #[must_use]
    pub fn cell(row: i32, col: i32) -> Self {
        Self {
            top: row,
            left: col,
            bottom: row,
            right: col,
        }
    }
    fn normalised(self) -> Self {
        Self {
            top: self.top.min(self.bottom),
            left: self.left.min(self.right),
            bottom: self.top.max(self.bottom),
            right: self.left.max(self.right),
        }
    }
    pub(crate) fn check(self) -> Result<Self> {
        let r = self.normalised();
        if r.top < 1 || r.left < 1 || r.bottom > MAX_ROW || r.right > MAX_COLUMN {
            return Err(CalcError::Cell("the range is outside the sheet".into()));
        }
        Ok(r)
    }
    pub(crate) fn cells(self) -> usize {
        let rows = usize::try_from(self.bottom - self.top + 1).unwrap_or(0);
        let cols = usize::try_from(self.right - self.left + 1).unwrap_or(0);
        rows.saturating_mul(cols)
    }
    pub(crate) fn contains(self, row: i32, col: i32) -> bool {
        (self.top..=self.bottom).contains(&row) && (self.left..=self.right).contains(&col)
    }
    /// Whether the two share a cell.
    pub(crate) fn touches(self, other: Self) -> bool {
        self.top <= other.bottom
            && other.top <= self.bottom
            && self.left <= other.right
            && other.left <= self.right
    }
    /// Whether all of `other` is in this range.
    pub(crate) fn holds(self, other: Self) -> bool {
        self.contains(other.top, other.left) && self.contains(other.bottom, other.right)
    }
    /// Every (row, column), row by row.
    pub(crate) fn positions(self) -> impl Iterator<Item = (i32, i32)> {
        (self.top..=self.bottom).flat_map(move |r| (self.left..=self.right).map(move |c| (r, c)))
    }
    /// `B2` or `B2:D9`.
    #[must_use]
    pub fn a1(self) -> String {
        let one = |r: i32, c: i32| format!("{}{r}", structref::column_letters(c));
        if self.top == self.bottom && self.left == self.right {
            one(self.top, self.left)
        } else {
            format!(
                "{}:{}",
                one(self.top, self.left),
                one(self.bottom, self.right)
            )
        }
    }
    /// `$B$2` or `$B$2:$D$9`.
    #[must_use]
    pub fn absolute(self) -> String {
        let one = |r: i32, c: i32| format!("${}${r}", structref::column_letters(c));
        if self.top == self.bottom && self.left == self.right {
            one(self.top, self.left)
        } else {
            format!(
                "{}:{}",
                one(self.top, self.left),
                one(self.bottom, self.right)
            )
        }
    }
}

/// A place in the workbook found from what was typed in the name box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    /// Sheet.
    pub sheet: String,
    /// Cells.
    pub range: CellRange,
}

/// A named cell or range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedRange {
    /// Name.
    pub name: String,
    /// The sheet it is limited to, or `None` for the whole workbook.
    pub scope: Option<String>,
    /// What it points at, e.g. `Summary!$C$2`.
    pub refers_to: String,
}

/// A format change for a range of cells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FormatChange {
    /// A number format preset or custom code.
    NumberFormat(String),
    /// One more (`1`) or fewer (`-1`) decimal places.
    Decimals(i32),
    /// Bold on or off.
    Bold(bool),
    /// Italic on or off.
    Italic(bool),
    /// Fill colour `#RRGGBB`, or `None` for no fill.
    Fill(Option<String>),
    /// `general`, `left`, `center` or `right`.
    Align(String),
    /// Text colour `#RRGGBB`, or `None` for the text's own.
    TextColor(Option<String>),
    /// `top`, `middle`, `bottom`, or `general` (not set).
    Vertical(String),
    /// Lines on the edges of the range.
    Border(BorderChange),
}

/// How a cell looks, for the grid and the document's tables.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CellLook {
    /// Bold.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    /// Italic.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    /// Fill colour `#RRGGBB`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    /// `left`, `center` or `right` when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    /// Text colour `#RRGGBB`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// `top`, `middle` or `bottom` when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valign: Option<String>,
    /// The edges with a line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub borders: Option<CellBorders>,
}

impl CellLook {
    /// Whether nothing is set.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// Whether it shows on a cell that holds nothing.
    #[must_use]
    pub fn shows_when_empty(&self) -> bool {
        self.fill.is_some() || self.borders.is_some()
    }
}

/// Size, hidden state and freeze panes of a sheet window.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SheetLayout {
    /// Rows frozen at the top.
    pub frozen_rows: i32,
    /// Columns frozen at the left.
    pub frozen_columns: i32,
    /// Tab colour `#RRGGBB`.
    pub color: Option<String>,
}

/// Number format presets offered on the ribbon.
#[must_use]
pub fn number_format_preset(name: &str) -> Option<&'static str> {
    Some(match name {
        "general" => "general",
        "number" => "#,##0.00",
        "thousands" => "#,##0",
        "percent" => "0.00%",
        "taka" => "\"৳\"#,##0.00",
        "accounting" => "#,##0.00;(#,##0.00);\"-\"",
        "date" => "dd-mmm-yyyy",
        _ => return None,
    })
}

/// Whether a number format code has a day, month, year, hour or second in
/// it, outside `"text"`, `[colours]` and `\\x`.
fn is_date_format(code: &str) -> bool {
    let mut until = None;
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        match (until, c) {
            (Some(end), _) => {
                if c == end {
                    until = None;
                }
            }
            (None, '"') => until = Some('"'),
            (None, '[') => until = Some(']'),
            (None, '\\' | '_' | '*') => {
                chars.next();
            }
            (None, c) if matches!(c.to_ascii_lowercase(), 'd' | 'm' | 'y' | 'h' | 's') => {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// An alignment word (`general`, `left`, `center`, `right`) as the engine
/// has it.
fn alignment(word: &str) -> Result<HorizontalAlignment> {
    Ok(match word {
        "general" => HorizontalAlignment::General,
        "left" => HorizontalAlignment::Left,
        "center" => HorizontalAlignment::Center,
        "right" => HorizontalAlignment::Right,
        _ => return Err(CalcError::Cell(format!("unknown alignment {word}"))),
    })
}

/// A checked `#RRGGBB` as the engine keeps it.
fn colour(hex: Option<&str>) -> Color {
    hex.map_or(Color::None, |c| Color::Rgb(c.to_uppercase()))
}

pub(crate) fn is_hex_colour(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub(crate) fn colour_hex(c: &Color) -> Option<String> {
    match c {
        Color::Rgb(s) if is_hex_colour(s) => Some(s.to_uppercase()),
        Color::Rgb(s) if s.len() == 9 && s.starts_with('#') => {
            // #AARRGGBB from some files.
            Some(format!("#{}", &s[3..]).to_uppercase())
        }
        _ => None,
    }
}

/// Changes the decimal places of a number format.
fn shift_decimals(fmt: &str, by: i32) -> String {
    let base = if fmt.eq_ignore_ascii_case("general") {
        "0".to_owned()
    } else {
        fmt.to_owned()
    };
    // Act on each section (`;`) at its last run of 0s and #s.
    base.split(';')
        .map(|section| {
            let chars: Vec<char> = section.chars().collect();
            let Some(last) = chars.iter().rposition(|c| *c == '0' || *c == '#') else {
                return section.to_owned();
            };
            let dot = chars[..=last].iter().rposition(|c| *c == '.');
            let decimals = dot.map_or(0, |d| last - d);
            let int_end = dot.unwrap_or(last + 1);
            let head: String = chars[..int_end].iter().collect();
            let tail: String = chars[last + 1..].iter().collect();
            let wanted = (i32::try_from(decimals).unwrap_or(0) + by).clamp(0, 10);
            let wanted = usize::try_from(wanted).unwrap_or(0);
            if wanted == 0 {
                format!("{head}{tail}")
            } else {
                format!("{head}.{}{tail}", "0".repeat(wanted))
            }
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// DocuGrid's naming rule for new tables and named cells (design decision 6:
/// English letters, digits, `_` and `.`, at most 64 characters).
pub fn check_new_name(name: &str) -> Result<()> {
    let bad = |why: &str| Err(CalcError::Table(format!("the name {name:?} {why}")));
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return bad("is empty");
    };
    if name.chars().count() > MAX_NAME_CHARS {
        return bad("is longer than 64 characters");
    }
    if !(first.is_ascii_alphabetic() || first == '_') {
        return bad("must start with an English letter or underscore");
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
        return bad("may only hold English letters, digits, underscores and full stops");
    }
    let upper = name.to_uppercase();
    if upper == "R" || upper == "C" || looks_like_cell(&upper) || looks_like_r1c1(&upper) {
        return bad("looks like a cell address");
    }
    if upper == "TRUE" || upper == "FALSE" {
        return bad("is reserved");
    }
    Ok(())
}

fn check_sheet_name(name: &str) -> Result<()> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 31 {
        return Err(CalcError::Cell(
            "a sheet name needs 1 to 31 characters".into(),
        ));
    }
    if n.chars()
        .any(|c| matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':') || c.is_control())
        || n.starts_with('\'')
        || n.ends_with('\'')
    {
        return Err(CalcError::Cell(
            "a sheet name cannot hold \\ / ? * [ ] : or start or end with '".into(),
        ));
    }
    if n.eq_ignore_ascii_case(META_SHEET) || n.eq_ignore_ascii_case(SCRATCH_SHEET) {
        return Err(CalcError::Cell(format!("{n} is reserved")));
    }
    Ok(())
}

/// Parses `C5`, `$C$5`, `C5:D9` (no sheet).
fn parse_a1_range(s: &str) -> Option<CellRange> {
    fn one(s: &str) -> Option<(i32, i32)> {
        let s = s.replace('$', "");
        let letters = s.chars().take_while(char::is_ascii_alphabetic).count();
        if letters == 0 || letters > 3 {
            return None;
        }
        let (l, d) = s.split_at(letters);
        let row: i32 = d.parse().ok()?;
        let mut col = 0i32;
        for c in l.chars() {
            col = col * 26 + i32::from(c.to_ascii_uppercase() as u8 - b'A' + 1);
        }
        ((1..=MAX_ROW).contains(&row) && (1..=MAX_COLUMN).contains(&col)).then_some((row, col))
    }
    let (a, b) = match s.split_once(':') {
        Some((a, b)) => (one(a)?, one(b)?),
        None => {
            let a = one(s)?;
            (a, a)
        }
    };
    Some(
        CellRange {
            top: a.0,
            left: a.1,
            bottom: b.0,
            right: b.1,
        }
        .normalised(),
    )
}

/// Splits `Sheet!A1` / `'My sheet'!A1:B2` into the sheet and the rest.
fn split_sheet(s: &str) -> (Option<String>, &str) {
    let s = s.trim().trim_start_matches('=');
    if let Some(rest) = s.strip_prefix('\'')
        && let Some(end) = rest.find("'!")
    {
        return (Some(rest[..end].replace("''", "'")), &rest[end + 2..]);
    }
    match s.rsplit_once('!') {
        Some((sheet, rest)) => (Some(sheet.to_owned()), rest),
        None => (None, s),
    }
}

impl CalcWorkbook {
    // ----- undo ---------------------------------------------------------

    /// A copy of everything, to put back with [`Self::restore`].
    #[must_use]
    pub fn snapshot(&self) -> CalcSnapshot {
        CalcSnapshot {
            model: self.model.to_bytes(),
            tables: self.tables.clone(),
            formulas: self.formulas.clone(),
            broken: self.broken.clone(),
        }
    }

    /// Puts a snapshot back.
    ///
    /// # Errors
    /// [`CalcError::Engine`] if the snapshot cannot be read.
    pub fn restore(&mut self, s: &CalcSnapshot) -> Result<()> {
        self.model = Model::from_bytes(&s.model, "en").map_err(engine)?;
        self.tables.clone_from(&s.tables);
        self.formulas.clone_from(&s.formulas);
        self.broken.clone_from(&s.broken);
        // The settings may have changed since.
        self.rewrite_settings();
        self.model.evaluate();
        Ok(())
    }

    /// A workbook of its own with all that this one has.
    ///
    /// # Errors
    /// The copy can't be read back.
    pub fn copy(&self) -> Result<Self> {
        let mut copy = Self::new();
        copy.settings.clone_from(&self.settings);
        copy.restore(&self.snapshot())?;
        Ok(copy)
    }

    // ----- typing and paste -----------------------------------------------

    fn header_table_at(&self, sheet: &str, row: i32, col: i32) -> Option<&TableGeometry> {
        self.tables.values().find(|t| {
            t.sheet == sheet
                && t.header_row == row
                && (t.left_col..t.left_col + t.columns.len() as i32).contains(&col)
        })
    }

    /// Writes a block of cells (typing, Enter, paste). Header cells of a
    /// table cannot be typed over: they hold its column names.
    ///
    /// # Errors
    /// Too many cells, a header cell, or a formula IronCalc cannot read.
    pub fn set_cells(
        &mut self,
        sheet: &str,
        top: i32,
        left: i32,
        rows: Vec<Vec<CellInput>>,
    ) -> Result<()> {
        let count: usize = rows.iter().map(Vec::len).sum();
        if count > MAX_PASTE_CELLS {
            return Err(CalcError::Cell(format!(
                "{count} cells is more than one paste takes ({MAX_PASTE_CELLS})"
            )));
        }
        self.sheet_index(sheet)?;
        for (r, line) in rows.iter().enumerate() {
            for (c, input) in line.iter().enumerate() {
                let row = top + i32::try_from(r).unwrap_or(i32::MAX);
                let col = left + i32::try_from(c).unwrap_or(i32::MAX);
                Self::check_cell(row, col)?;
                // Rule 3: a formula naming a table, column, sheet or named
                // cell that isn't here is refused, not kept as #REF!.
                if let CellInput::Formula(f) = input
                    && let Some(problem) = self.name_problem(f)
                {
                    return Err(CalcError::Cell(format!(
                        "{}{row}: {problem}",
                        structref::column_letters(col)
                    )));
                }
                if let Some(t) = self.header_table_at(sheet, row, col) {
                    return Err(CalcError::Table(format!(
                        "{}{row} is a column heading of table {}; rename the table's columns there instead",
                        structref::column_letters(col),
                        t.name
                    )));
                }
            }
        }
        for (r, line) in rows.into_iter().enumerate() {
            for (c, input) in line.into_iter().enumerate() {
                let row = top + i32::try_from(r).unwrap_or(0);
                let col = left + i32::try_from(c).unwrap_or(0);
                self.set_cell(sheet, row, col, input)?;
            }
        }
        Ok(())
    }

    /// Clears values and formulas in a range (formats stay). Table column
    /// headings are left alone.
    ///
    /// # Errors
    /// Unknown sheet or a range off the sheet.
    pub fn clear_range(&mut self, sheet: &str, range: CellRange) -> Result<()> {
        let range = range.check()?;
        let index = self.sheet_index(sheet)?;
        let cells: Vec<(i32, i32)> = self
            .model
            .workbook
            .worksheet(index)
            .map_err(engine)?
            .sheet_data
            .cells()
            .filter(|(r, c, _)| range.contains(*r, *c))
            .map(|(r, c, _)| (r, c))
            .collect();
        for (row, col) in cells {
            if self.header_table_at(sheet, row, col).is_some() || self.is_covered(index, row, col) {
                continue;
            }
            let addr = CellAddress {
                sheet: sheet.to_owned(),
                row,
                col,
            };
            self.formulas.remove(&addr);
            self.broken.remove(&addr);
            self.model
                .set_user_input(index, row, col, String::new())
                .map_err(engine)?;
        }
        Ok(())
    }

    /// What to put back in a cell to recreate it: the source formula, the
    /// engine's formula, or the value.
    pub(crate) fn cell_input_at(&self, sheet: &str, index: u32, row: i32, col: i32) -> CellInput {
        if let Some(f) = self.formula(sheet, row, col) {
            return CellInput::Formula(f.to_owned());
        }
        if let Ok(Some(f)) = self.model.get_cell_formula(index, row, col) {
            return CellInput::Formula(f);
        }
        match self.value(sheet, row, col) {
            Ok(CalcValue::Number(n)) => CellInput::Number(n),
            Ok(CalcValue::Bool(b)) => CellInput::Bool(b),
            Ok(CalcValue::Text(t) | CalcValue::Error(t)) => CellInput::Text(t),
            _ => CellInput::Empty,
        }
    }

    // ----- names ------------------------------------------------------------

    fn name_taken(&self, name: &str, skip: Option<&str>) -> Option<String> {
        let lower = name.to_lowercase();
        let skip = skip.map(str::to_lowercase);
        if skip.as_deref() == Some(lower.as_str()) {
            return None;
        }
        if let Some(t) = self.tables.get(&lower) {
            return Some(format!("a table named {} already exists", t.name));
        }
        self.model
            .get_defined_name_list()
            .into_iter()
            .find(|(n, _, _)| n.to_lowercase() == lower)
            .map(|(n, _, _)| format!("a named cell called {n} already exists"))
    }

    /// Checks that `name` is a valid table or cell name nothing else uses
    /// (`skip` is the old name during a rename).
    ///
    /// # Errors
    /// A bad or taken name.
    pub fn check_free_name(&self, name: &str, skip: Option<&str>) -> Result<()> {
        check_new_name(name)?;
        if crate::settings::is_settings(name) {
            return Err(CalcError::Table(format!(
                "the name {name} is kept for the document's settings"
            )));
        }
        match self.name_taken(name, skip) {
            Some(why) => Err(CalcError::Table(why)),
            None => Ok(()),
        }
    }

    /// The first free `TableN` name.
    #[must_use]
    pub fn next_table_name(&self) -> String {
        (1..)
            .map(|n| format!("Table{n}"))
            .find(|n| self.name_taken(n, None).is_none())
            .unwrap_or_else(|| "Table".into())
    }

    fn rename_in_sources(&mut self, rename: Rename<'_>) {
        for f in self.formulas.values_mut() {
            let next = structref::rename_refs(f, rename);
            if next != *f {
                *f = next;
            }
        }
    }

    /// What each filled cell of the workbook holds, by sheet (in the
    /// workbook's order), row and column: its formula, if it has one, and
    /// its value as shown. For comparing two workbooks.
    #[must_use]
    pub fn contents(&self) -> BTreeMap<(usize, i32, i32), (Option<String>, String)> {
        let mut out = BTreeMap::new();
        for (at, sheet) in self.sheet_names().iter().enumerate() {
            let cells = self
                .sheet_index(sheet)
                .ok()
                .and_then(|i| self.model.workbook.worksheet(i).ok());
            for (row, col, _) in cells.iter().flat_map(|w| w.sheet_data.cells()) {
                let shown = self.formatted(sheet, row, col).unwrap_or_default();
                let formula = self.formula(sheet, row, col).map(str::to_owned);
                if formula.is_some() || !shown.is_empty() {
                    out.insert((at, row, col), (formula, shown));
                }
            }
        }
        out
    }

    /// The lowest row on a sheet that holds a value or belongs to a table
    /// (0 when the sheet is empty).
    ///
    /// # Errors
    /// Unknown sheet.
    pub fn last_used_row(&self, sheet: &str) -> Result<i32> {
        let index = self.sheet_index(sheet)?;
        let cells = self
            .model
            .workbook
            .worksheet(index)
            .map_err(engine)?
            .sheet_data
            .cells()
            .filter(|(r, c, _)| !matches!(self.value(sheet, *r, *c), Ok(CalcValue::Empty)))
            .map(|(r, _, _)| r)
            .max()
            .unwrap_or(0);
        let tables = self
            .tables()
            .filter(|t| t.sheet == sheet)
            .map(|t| t.header_row + t.rows.max(1) + i32::from(t.totals))
            .max()
            .unwrap_or(0);
        Ok(cells.max(tables))
    }

    // ----- tables -------------------------------------------------------------

    /// Makes a table from the selected cells. With `header`, the first row
    /// gives the column names; without it, a header row `Column1, Column2…`
    /// is added above and the cells move down one row.
    ///
    /// # Errors
    /// A bad or taken name, too large a range, or overlap with a table.
    pub fn create_table_from_range(
        &mut self,
        sheet: &str,
        range: CellRange,
        name: &str,
        header: bool,
    ) -> Result<()> {
        let range = range.check()?;
        self.check_free_name(name, None)?;
        let index = self.sheet_index(sheet)?;
        let width = range.right - range.left + 1;
        if width as usize > MAX_TABLE_COLUMNS {
            return Err(CalcError::Table(format!(
                "a table holds at most {MAX_TABLE_COLUMNS} columns"
            )));
        }
        let data_top = if header { range.top + 1 } else { range.top };
        let data_rows = usize::try_from(range.bottom - data_top + 1).unwrap_or(0);
        if data_rows > MAX_CALC_ROWS {
            return Err(CalcError::TooManyRows {
                rows: data_rows,
                limit: MAX_CALC_ROWS,
            });
        }
        let mut columns = Vec::new();
        let mut seen = BTreeSet::new();
        for c in 0..width {
            let col = range.left + c;
            let mut label = if header {
                self.formatted(sheet, range.top, col)
                    .unwrap_or_default()
                    .trim()
                    .to_owned()
            } else {
                String::new()
            };
            if label.is_empty() {
                label = format!("Column{}", c + 1);
            }
            let mut unique = label.clone();
            let mut n = 2;
            while !seen.insert(unique.to_lowercase()) {
                unique = format!("{label}{n}");
                n += 1;
            }
            columns.push(unique);
        }
        if !header && range.bottom < MAX_ROW {
            // The cells move down one row: the row below must be free.
            let below = range.bottom + 1;
            for col in range.left..=range.right {
                if !matches!(self.value(sheet, below, col), Ok(CalcValue::Empty)) {
                    return Err(CalcError::Table(format!(
                        "row {below} below the selection is not empty; tick \"First row holds headers\" or make room"
                    )));
                }
            }
        }
        let mut rows = Vec::with_capacity(data_rows);
        for row in data_top..=range.bottom {
            rows.push(
                (range.left..=range.right)
                    .map(|col| self.cell_input_at(sheet, index, row, col))
                    .collect(),
            );
        }
        if !header {
            // Clear the old positions first so nothing is left behind.
            self.clear_range(sheet, range)?;
        }
        self.create_table(
            TableSpec {
                name: name.to_owned(),
                sheet: sheet.to_owned(),
                header_row: range.top,
                left_col: range.left,
                columns,
            },
            rows,
        )
    }

    /// Makes an empty table with `Column1…` headings at a cell.
    ///
    /// # Errors
    /// A bad or taken name, a size out of range, or cells that are not empty.
    pub fn create_blank_table(
        &mut self,
        sheet: &str,
        row: i32,
        col: i32,
        name: &str,
        columns: i32,
        rows: i32,
    ) -> Result<()> {
        if !(1..=MAX_BLANK_COLUMNS).contains(&columns) || !(1..=MAX_BLANK_ROWS).contains(&rows) {
            return Err(CalcError::Table(format!(
                "a blank table has 1 to {MAX_BLANK_COLUMNS} columns and 1 to {MAX_BLANK_ROWS} rows"
            )));
        }
        self.check_free_name(name, None)?;
        let index = self.sheet_index(sheet)?;
        let area = CellRange {
            top: row,
            left: col,
            bottom: row + rows,
            right: col + columns - 1,
        }
        .check()?;
        let busy = self
            .model
            .workbook
            .worksheet(index)
            .map_err(engine)?
            .sheet_data
            .cells()
            .any(|(r, c, _)| {
                area.contains(r, c) && !matches!(self.value(sheet, r, c), Ok(CalcValue::Empty))
            });
        if busy {
            return Err(CalcError::Table(
                "some of those cells are not empty; pick an empty spot".into(),
            ));
        }
        let width = usize::try_from(columns).unwrap_or(0);
        self.create_table(
            TableSpec {
                name: name.to_owned(),
                sheet: sheet.to_owned(),
                header_row: row,
                left_col: col,
                columns: (1..=columns).map(|n| format!("Column{n}")).collect(),
            },
            vec![vec![CellInput::Empty; width]; usize::try_from(rows).unwrap_or(0)],
        )
    }

    /// Renames a table and every formula that uses it.
    ///
    /// # Errors
    /// Unknown table, or a bad or taken name.
    pub fn rename_table(&mut self, old: &str, new: &str) -> Result<()> {
        let key = old.to_lowercase();
        let mut t = self
            .tables
            .get(&key)
            .cloned()
            .ok_or_else(|| CalcError::Table(format!("there is no table named {old}")))?;
        self.check_free_name(new, Some(old))?;
        let old_name = t.name.clone();
        t.name = new.to_owned();
        self.tables.remove(&key);
        self.tables.insert(new.to_lowercase(), t);
        self.rename_in_sources(Rename::Table {
            old: &old_name,
            new,
        });
        self.rewrite_all()
    }

    /// Deletes a table. With `keep_cells` its cells stay as a plain range;
    /// otherwise they are cleared. Formulas that used it show `#REF!`.
    ///
    /// # Errors
    /// Unknown table.
    pub fn delete_table(&mut self, name: &str, keep_cells: bool) -> Result<()> {
        let t = self
            .table(name)
            .cloned()
            .ok_or_else(|| CalcError::Table(format!("there is no table named {name}")))?;
        if !keep_cells {
            let (top, bottom, left, right) = table_bounds(&t);
            // Drop the definition first so the headings can be cleared.
            self.tables.remove(&t.name.to_lowercase());
            self.clear_range(
                &t.sheet,
                CellRange {
                    top,
                    left,
                    bottom,
                    right,
                },
            )?;
            return self.rewrite_all();
        }
        self.drop_table(name)
    }

    /// Turns a table into plain cells. Formulas that used it keep working:
    /// they are fixed to the cell ranges they cover now.
    ///
    /// # Errors
    /// Unknown table.
    pub fn convert_table_to_range(&mut self, name: &str) -> Result<()> {
        let t = self
            .table(name)
            .cloned()
            .ok_or_else(|| CalcError::Table(format!("there is no table named {name}")))?;
        let lower = t.name.to_lowercase();
        let (top, bottom, left, right) = table_bounds(&t);
        let inside = CellRange {
            top,
            left,
            bottom,
            right,
        };
        let freeze: Vec<CellAddress> = self
            .formulas
            .iter()
            .filter(|(a, f)| {
                structref::table_names(f).contains(&lower)
                    || (a.sheet == t.sheet && inside.contains(a.row, a.col) && f.contains('['))
            })
            .filter(|(a, _)| !self.broken.contains_key(*a))
            .map(|(a, _)| a.clone())
            .collect();
        for addr in freeze {
            let index = self.sheet_index(&addr.sheet)?;
            if let Ok(Some(f)) = self.model.get_cell_formula(index, addr.row, addr.col) {
                self.formulas.insert(addr, f);
            }
        }
        self.drop_table(name)
    }

    /// Changes a table's size: data rows and columns. New columns take the
    /// heading already in the cell, or `ColumnN`.
    ///
    /// # Errors
    /// Unknown table, a size out of range, or overlap.
    pub fn resize_table(&mut self, name: &str, rows: i32, columns: i32) -> Result<()> {
        let key = name.to_lowercase();
        let t = self
            .tables
            .get(&key)
            .cloned()
            .ok_or_else(|| CalcError::Table(format!("there is no table named {name}")))?;
        let rows_u =
            usize::try_from(rows).map_err(|_| CalcError::Table("rows must be 0 or more".into()))?;
        if rows_u > MAX_CALC_ROWS {
            return Err(CalcError::TooManyRows {
                rows: rows_u,
                limit: MAX_CALC_ROWS,
            });
        }
        let cols = usize::try_from(columns).unwrap_or(0);
        if cols == 0 || cols > MAX_TABLE_COLUMNS {
            return Err(CalcError::Table(format!(
                "a table needs between 1 and {MAX_TABLE_COLUMNS} columns"
            )));
        }
        let mut g = t.clone();
        g.rows = rows;
        g.columns.truncate(cols);
        let mut seen: BTreeSet<String> = g.columns.iter().map(|c| c.to_lowercase()).collect();
        for i in g.columns.len()..cols {
            let col = t.left_col + i32::try_from(i).unwrap_or(0);
            Self::check_cell(t.header_row, col)?;
            let here = self
                .formatted(&t.sheet, t.header_row, col)
                .unwrap_or_default()
                .trim()
                .to_owned();
            let mut label = if here.is_empty() {
                format!("Column{}", i + 1)
            } else {
                here
            };
            let base = label.clone();
            let mut n = 2;
            while !seen.insert(label.to_lowercase()) {
                label = format!("{base}{n}");
                n += 1;
            }
            g.columns.push(label);
        }
        self.check_room(&g, rows_u, Some(&key))?;
        self.tables.insert(key, g);
        self.tidy_merges(&t.sheet)?;
        self.rewrite_all()
    }

    // ----- sheets ---------------------------------------------------------------

    /// Renames a sheet and every reference to it.
    ///
    /// # Errors
    /// Unknown sheet, or a bad or taken name.
    pub fn rename_sheet(&mut self, old: &str, new: &str) -> Result<()> {
        let index = self.sheet_index(old)?;
        let new = new.trim();
        check_sheet_name(new)?;
        if old != new
            && self
                .sheet_names()
                .iter()
                .any(|s| s.eq_ignore_ascii_case(new) && !s.eq_ignore_ascii_case(old))
        {
            return Err(CalcError::Cell(format!(
                "a sheet named {new} already exists"
            )));
        }
        self.model
            .rename_sheet_by_index(index, new)
            .map_err(engine)?;
        for t in self.tables.values_mut() {
            if t.sheet == old {
                t.sheet = new.to_owned();
            }
        }
        let rekey = |m: &mut BTreeMap<CellAddress, _>| {
            let moved: Vec<CellAddress> = m.keys().filter(|a| a.sheet == old).cloned().collect();
            for a in moved {
                if let Some(v) = m.remove(&a) {
                    m.insert(
                        CellAddress {
                            sheet: new.to_owned(),
                            ..a
                        },
                        v,
                    );
                }
            }
        };
        rekey(&mut self.formulas);
        {
            let moved: Vec<CellAddress> = self
                .broken
                .keys()
                .filter(|a| a.sheet == old)
                .cloned()
                .collect();
            for a in moved {
                if let Some(v) = self.broken.remove(&a) {
                    self.broken.insert(
                        CellAddress {
                            sheet: new.to_owned(),
                            ..a
                        },
                        v,
                    );
                }
            }
        }
        self.rename_in_sources(Rename::Sheet { old, new });
        self.rewrite_all()
    }

    /// Deletes a sheet with its tables. Returns the tables that went.
    ///
    /// # Errors
    /// Unknown sheet, or the last sheet.
    pub fn delete_sheet(&mut self, sheet: &str) -> Result<Vec<String>> {
        let index = self.sheet_index(sheet)?;
        let names = self.sheet_names();
        if names.len() <= 1 {
            return Err(CalcError::Cell("the last sheet cannot be deleted".into()));
        }
        if !self.is_sheet_hidden(sheet)
            && names
                .iter()
                .filter(|s| *s != sheet && !self.is_sheet_hidden(s))
                .count()
                == 0
        {
            return Err(CalcError::Cell(
                "this is the only shown sheet; show another sheet first".into(),
            ));
        }
        let gone: Vec<String> = self
            .tables
            .values()
            .filter(|t| t.sheet == sheet)
            .map(|t| t.name.clone())
            .collect();
        self.tables.retain(|_, t| t.sheet != sheet);
        self.formulas.retain(|a, _| a.sheet != sheet);
        self.broken.retain(|a, _| a.sheet != sheet);
        self.model.delete_sheet(index).map_err(engine)?;
        self.rewrite_all()?;
        Ok(gone)
    }

    /// Copies a sheet (cells, formats and formulas as they calculate now;
    /// tables stay with the original). Returns the new sheet's name.
    ///
    /// # Errors
    /// Unknown sheet.
    pub fn duplicate_sheet(&mut self, sheet: &str) -> Result<String> {
        let index = self.sheet_index(sheet)?;
        let (name, _) = self.model.duplicate_sheet(index).map_err(engine)?;
        Ok(name)
    }

    /// Moves a sheet one place left (`-1`) or right (`1`).
    ///
    /// # Errors
    /// Unknown sheet or no room to move.
    pub fn move_sheet(&mut self, sheet: &str, by: i32) -> Result<()> {
        let index = i64::from(self.sheet_index(sheet)?);
        let count = i64::try_from(self.model.workbook.worksheets.len()).unwrap_or(0);
        let to = index + i64::from(by.signum());
        if to < 0 || to >= count {
            return Err(CalcError::Cell(format!(
                "{sheet} cannot move further that way"
            )));
        }
        self.model
            .move_sheet(
                u32::try_from(index).unwrap_or(0),
                u32::try_from(to).unwrap_or(0),
            )
            .map_err(engine)
    }

    /// Sets or clears a sheet's tab colour (`#RRGGBB`).
    ///
    /// # Errors
    /// Unknown sheet or a bad colour.
    pub fn set_sheet_color(&mut self, sheet: &str, color: Option<&str>) -> Result<()> {
        let index = self.sheet_index(sheet)?;
        let c = match color {
            Some(hex) if is_hex_colour(hex) => Color::Rgb(hex.to_uppercase()),
            Some(_) => return Err(CalcError::Cell("colours are written #RRGGBB".into())),
            None => Color::None,
        };
        self.model.set_sheet_color(index, &c).map_err(engine)
    }

    /// Freeze panes, tab colour.
    ///
    /// # Errors
    /// Unknown sheet.
    pub fn sheet_layout(&self, sheet: &str) -> Result<SheetLayout> {
        let index = self.sheet_index(sheet)?;
        let w = self.model.workbook.worksheet(index).map_err(engine)?;
        Ok(SheetLayout {
            frozen_rows: w.frozen_rows,
            frozen_columns: w.frozen_columns,
            color: colour_hex(&w.color),
        })
    }

    /// Freezes the top rows and left columns (0 to unfreeze).
    ///
    /// # Errors
    /// Unknown sheet or counts out of range.
    pub fn set_freeze(&mut self, sheet: &str, rows: i32, columns: i32) -> Result<()> {
        let index = self.sheet_index(sheet)?;
        if !(0..=200).contains(&rows) || !(0..=50).contains(&columns) {
            return Err(CalcError::Cell(
                "freeze up to 200 rows and 50 columns".into(),
            ));
        }
        self.model.set_frozen_rows(index, rows).map_err(engine)?;
        self.model
            .set_frozen_columns(index, columns)
            .map_err(engine)
    }

    // ----- named cells ------------------------------------------------------------

    /// Every named cell or range, by name.
    #[must_use]
    pub fn named_ranges(&self) -> Vec<NamedRange> {
        let sheets = &self.model.workbook.worksheets;
        let mut out: Vec<NamedRange> = self
            .model
            .get_defined_name_list()
            .into_iter()
            .map(|(name, scope, formula)| NamedRange {
                name,
                scope: scope
                    .and_then(|i| sheets.get(i as usize))
                    .map(|w| w.name.clone()),
                refers_to: formula.trim_start_matches('=').to_owned(),
            })
            .collect();
        out.sort_by_key(|n| n.name.to_lowercase());
        out
    }

    pub(crate) fn named(&self, name: &str) -> Result<NamedRange> {
        let lower = name.to_lowercase();
        self.named_ranges()
            .into_iter()
            .find(|n| n.name.to_lowercase() == lower)
            .ok_or_else(|| CalcError::Table(format!("there is no named cell called {name}")))
    }

    fn scope_index(&self, scope: Option<&str>) -> Result<Option<u32>> {
        scope.map(|s| self.sheet_index(s)).transpose()
    }

    fn check_refers_to(refers_to: &str) -> Result<String> {
        let r = refers_to.trim().trim_start_matches('=').trim();
        // Only plain cell references: no functions, operators or tables.
        if !crate::is_pill_reference(r) || r.contains('[') || !r.contains('!') {
            return Err(CalcError::Cell(
                "a name points at cells, such as Summary!$C$2 or Data!$B$2:$B$9".into(),
            ));
        }
        let (_, cells) = split_sheet(r);
        if parse_a1_range(cells).is_none() {
            return Err(CalcError::Cell(format!("{r} is not a cell or range")));
        }
        Ok(r.to_owned())
    }

    /// Names a cell or range.
    ///
    /// # Errors
    /// A bad or taken name, or a reference that is not plain cells.
    pub fn define_name(&mut self, name: &str, scope: Option<&str>, refers_to: &str) -> Result<()> {
        self.check_free_name(name, None)?;
        let r = Self::check_refers_to(refers_to)?;
        let scope = self.scope_index(scope)?;
        self.model
            .new_defined_name(name, scope, &r)
            .map_err(engine)?;
        self.rewrite_all()
    }

    /// Renames a named cell, and changes what it points at.
    ///
    /// # Errors
    /// Unknown name, a bad or taken new name, or a bad reference.
    pub fn update_name(&mut self, old: &str, new: &str, refers_to: &str) -> Result<()> {
        let current = self.named(old)?;
        self.check_free_name(new, Some(&current.name))?;
        let r = Self::check_refers_to(refers_to)?;
        let scope = self.scope_index(current.scope.as_deref())?;
        self.model
            .update_defined_name(&current.name, scope, new, scope, &r)
            .map_err(engine)?;
        if current.name != new {
            self.rename_in_sources(Rename::Name {
                old: &current.name,
                new,
            });
        }
        self.rewrite_all()
    }

    /// Removes a named cell; formulas that used it show `#NAME?`.
    ///
    /// # Errors
    /// Unknown name.
    pub fn delete_name(&mut self, name: &str) -> Result<()> {
        let current = self.named(name)?;
        let scope = self.scope_index(current.scope.as_deref())?;
        self.model
            .delete_defined_name(&current.name, scope)
            .map_err(engine)?;
        self.rewrite_all()
    }

    /// Finds what was typed in the name box: `C5`, `B2:D9`, `Sheet!A1`, a
    /// table or a named cell. `sheet` is the sheet on screen.
    #[must_use]
    pub fn locate(&self, sheet: &str, text: &str) -> Option<Location> {
        let text = text.trim();
        if let Some(t) = self.table(text) {
            let (top, bottom, left, right) = table_bounds(t);
            return Some(Location {
                sheet: t.sheet.clone(),
                range: CellRange {
                    top,
                    left,
                    bottom,
                    right,
                },
            });
        }
        let refers = self
            .named(text)
            .map(|n| n.refers_to)
            .unwrap_or_else(|_| text.to_owned());
        let (s, cells) = split_sheet(&refers);
        let range = parse_a1_range(cells)?;
        let sheet = s.unwrap_or_else(|| sheet.to_owned());
        self.sheet_index(&sheet).ok()?;
        Some(Location { sheet, range })
    }

    /// The name of exactly this range, if it has one.
    #[must_use]
    pub fn name_of(&self, sheet: &str, range: CellRange) -> Option<String> {
        let range = range.normalised();
        self.named_ranges().into_iter().find_map(|n| {
            let (s, cells) = split_sheet(&n.refers_to);
            (s.as_deref() == Some(sheet) && parse_a1_range(cells) == Some(range)).then_some(n.name)
        })
    }

    /// Source formulas that use a table, sheet or name (for the impact
    /// check), as `Sheet!A1` addresses.
    #[must_use]
    pub fn formulas_using(&self, rename: Rename<'_>) -> Vec<CellAddress> {
        let mut out: Vec<CellAddress> = self
            .formulas
            .iter()
            .filter(|(_, f)| match rename {
                Rename::Table { old, .. } => {
                    structref::table_names(f).contains(&old.to_lowercase())
                }
                Rename::Name { old, .. } => structref::uses_name(f, old),
                Rename::Sheet { old, .. } => structref::uses_sheet(f, old),
            })
            .map(|(a, _)| a.clone())
            .collect();
        if let Rename::Table { old, .. } = rename
            && let Some(t) = self.table(old)
        {
            // `[@Col]` inside the table itself.
            for (a, f) in &self.formulas {
                if f.contains('[')
                    && t.contains_data_cell(&a.sheet, a.row, a.col)
                    && !out.contains(a)
                {
                    out.push(a.clone());
                }
            }
        }
        out
    }

    // ----- rows and columns ---------------------------------------------------------

    fn after_shift(
        &mut self,
        sheet: &str,
        (axis, at, delta): (Axis, i32, i32),
        shift: impl Fn(&CellAddress) -> Option<CellAddress>,
    ) -> Result<()> {
        // IronCalc leaves named cells where they were; they follow their
        // cells as formulas do (gap fix 1). A name whose cells are all
        // deleted points at `#REF!`.
        for (name, scope, formula) in self.model.get_defined_name_list() {
            let moved = shift_refs(&formula, sheet, axis, at, delta);
            if moved != formula {
                self.model
                    .update_defined_name(&name, scope, &name, scope, &moved)
                    .map_err(engine)?;
            }
        }
        let move_keys = |m: &mut BTreeMap<CellAddress, String>| {
            let old = std::mem::take(m);
            for (a, v) in old {
                if a.sheet != sheet {
                    m.insert(a, v);
                } else if let Some(n) = shift(&a) {
                    m.insert(n, v);
                }
            }
        };
        move_keys(&mut self.formulas);
        let old = std::mem::take(&mut self.broken);
        for (a, v) in old {
            if a.sheet != sheet {
                self.broken.insert(a, v);
            } else if let Some(n) = shift(&a) {
                self.broken.insert(n, v);
            }
        }
        // IronCalc moved plain A1 references; take its version of every
        // formula without a structured reference. Structured references
        // follow the tables' new positions when rewritten.
        let plain: Vec<CellAddress> = self
            .formulas
            .iter()
            .filter(|(_, f)| !f.contains('['))
            .map(|(a, _)| a.clone())
            .collect();
        for a in plain {
            let index = self.sheet_index(&a.sheet)?;
            if let Ok(Some(f)) = self.model.get_cell_formula(index, a.row, a.col) {
                self.formulas.insert(a, f);
            }
        }
        self.rewrite_all()
    }

    fn check_count(count: i32) -> Result<()> {
        if (1..=MAX_INSERT).contains(&count) {
            Ok(())
        } else {
            Err(CalcError::Cell(format!(
                "insert or delete 1 to {MAX_INSERT} at a time"
            )))
        }
    }

    /// Inserts rows above `row`. Inside a table's data the table grows.
    ///
    /// # Errors
    /// Unknown sheet, a count out of range, or a table that would run off
    /// the sheet.
    pub fn insert_rows(&mut self, sheet: &str, row: i32, count: i32) -> Result<()> {
        self.insert_rows_growing(sheet, row, count, None)
    }

    /// Inserts `count` data rows into table `name` before its data row `at`
    /// (1-based; one past the last adds them after it, above a totals
    /// row). Whole sheet rows move, as with [`Self::insert_rows`]; the rows
    /// a table on the pages gains (Phase 10 part 2).
    ///
    /// # Errors
    /// Unknown table, a row outside it, or as [`Self::insert_rows`].
    pub fn insert_table_rows(&mut self, name: &str, at: i32, count: i32) -> Result<()> {
        let t = self.table_named(name)?;
        if at < 1 || at > t.rows + 1 {
            return Err(CalcError::Table(format!(
                "table {} has no data row {at}",
                t.name
            )));
        }
        let key = name.to_lowercase();
        self.insert_rows_growing(&t.sheet, t.header_row + at, count, Some(&key))
    }

    /// Deletes `count` data rows of table `name` from its data row `at`
    /// (1-based), as [`Self::delete_rows`] does with their sheet rows.
    ///
    /// # Errors
    /// Unknown table, rows outside its data, or as [`Self::delete_rows`].
    pub fn delete_table_rows(&mut self, name: &str, at: i32, count: i32) -> Result<()> {
        let t = self.table_named(name)?;
        if at < 1 || count < 1 || at + count - 1 > t.rows {
            return Err(CalcError::Table(format!(
                "table {} has no data row {at}",
                t.name
            )));
        }
        self.delete_rows(&t.sheet, t.header_row + at, count)
    }

    /// A table's geometry by name (a copy).
    fn table_named(&self, name: &str) -> Result<TableGeometry> {
        self.table(name)
            .cloned()
            .ok_or_else(|| CalcError::Table(format!("there is no table named {name}")))
    }

    /// [`Self::insert_rows`]; table `grow` (by key) also grows when the
    /// rows go just below its last data row.
    fn insert_rows_growing(
        &mut self,
        sheet: &str,
        row: i32,
        count: i32,
        grow: Option<&str>,
    ) -> Result<()> {
        Self::check_count(count)?;
        Self::check_cell(row, 1)?;
        let index = self.sheet_index(sheet)?;
        let mut next = self.tables.clone();
        for (key, t) in next.iter_mut().filter(|(_, t)| t.sheet == sheet) {
            let (_, last, _, _) = table_bounds(t);
            let below = grow == Some(key.as_str()) && row == t.header_row + t.rows + 1;
            if row <= t.header_row {
                t.header_row += count;
            } else if row <= last || below {
                t.rows += count;
                if usize::try_from(t.rows).unwrap_or(usize::MAX) > MAX_CALC_ROWS {
                    return Err(CalcError::TooManyRows {
                        rows: usize::try_from(t.rows).unwrap_or(0),
                        limit: MAX_CALC_ROWS,
                    });
                }
            }
            if table_bounds(t).1 > MAX_ROW {
                return Err(CalcError::Table(format!(
                    "table {} would run off the sheet",
                    t.name
                )));
            }
        }
        self.model.insert_rows(index, row, count).map_err(engine)?;
        self.tables = next;
        self.after_shift(sheet, (Axis::Rows, row, count), |a| {
            Some(CellAddress {
                row: if a.row >= row { a.row + count } else { a.row },
                ..a.clone()
            })
        })
    }

    /// Deletes rows `row..row+count`. Inside a table's data the table
    /// shrinks; a table's heading row cannot be deleted this way.
    ///
    /// # Errors
    /// Unknown sheet, a count out of range, or a heading row in the range.
    pub fn delete_rows(&mut self, sheet: &str, row: i32, count: i32) -> Result<()> {
        Self::check_count(count)?;
        Self::check_cell(row, 1)?;
        let index = self.sheet_index(sheet)?;
        let end = row + count - 1;
        let mut next = self.tables.clone();
        for t in next.values_mut().filter(|t| t.sheet == sheet) {
            let (_, last, _, _) = table_bounds(t);
            let totals = t.totals.then_some(last);
            if (row..=end).contains(&t.header_row)
                || totals.is_some_and(|r| (row..=end).contains(&r))
            {
                return Err(CalcError::Table(format!(
                    "these rows include the heading of table {}; delete the table instead",
                    t.name
                )));
            }
            if end < t.header_row {
                t.header_row -= count;
            } else if row <= t.header_row + t.rows {
                let lo = row.max(t.header_row + 1);
                let hi = end.min(t.header_row + t.rows);
                t.rows -= (hi - lo + 1).max(0);
            }
        }
        self.keep_merged_content(sheet, false, row, end)?;
        self.model.delete_rows(index, row, count).map_err(engine)?;
        self.tables = next;
        self.after_shift(sheet, (Axis::Rows, row, -count), |a| {
            if a.row < row {
                Some(a.clone())
            } else if a.row <= end {
                None
            } else {
                Some(CellAddress {
                    row: a.row - count,
                    ..a.clone()
                })
            }
        })
    }

    /// Inserts columns left of `col`. Columns cannot be inserted inside a
    /// table (use Resize).
    ///
    /// # Errors
    /// Unknown sheet, a count out of range, or a column inside a table.
    pub fn insert_columns(&mut self, sheet: &str, col: i32, count: i32) -> Result<()> {
        self.insert_columns_growing(sheet, col, count, None)
    }

    /// Inserts `count` columns into table `name` before its column `at`
    /// (0-based; the column count adds them at its right end), named
    /// `Column4` and so on. Whole sheet columns move, as with
    /// [`Self::insert_columns`] (Phase 10 part 2).
    ///
    /// # Errors
    /// Unknown table, a column outside it, too many columns, another table
    /// cut through, or a table that would run off the sheet.
    pub fn insert_table_columns(&mut self, name: &str, at: usize, count: i32) -> Result<()> {
        let t = self.table_named(name)?;
        let wanted = usize::try_from(count).unwrap_or(0);
        if at > t.columns.len() {
            return Err(CalcError::Table(format!(
                "table {} has no column {}",
                t.name,
                at + 1
            )));
        }
        if t.columns.len() + wanted > MAX_TABLE_COLUMNS {
            return Err(CalcError::Table(format!(
                "a table holds at most {MAX_TABLE_COLUMNS} columns"
            )));
        }
        let col = t.left_col + i32::try_from(at).unwrap_or(0);
        let key = name.to_lowercase();
        self.insert_columns_growing(&t.sheet, col, count, Some(&key))
    }

    /// Deletes `count` columns of table `name` from its column `at`
    /// (0-based), with their sheet columns; one column at least stays.
    /// Formulas that use a deleted column by name break, as when the
    /// column is renamed away.
    ///
    /// # Errors
    /// Unknown table, columns outside it, all of its columns, or another
    /// table cut through.
    pub fn delete_table_columns(&mut self, name: &str, at: usize, count: i32) -> Result<()> {
        let t = self.table_named(name)?;
        let n = usize::try_from(count).unwrap_or(0);
        if n == 0 || at + n > t.columns.len() {
            return Err(CalcError::Table(format!(
                "table {} has no column {}",
                t.name,
                at + 1
            )));
        }
        if n == t.columns.len() {
            return Err(CalcError::Table(format!(
                "table {} needs one column at least; delete the table instead",
                t.name
            )));
        }
        let col = t.left_col + i32::try_from(at).unwrap_or(0);
        let key = name.to_lowercase();
        self.delete_columns_shrinking(&t.sheet, col, count, Some(&key))
    }

    /// [`Self::insert_columns`]; inside table `grow` (by key), or just right
    /// of it, the columns join that table.
    fn insert_columns_growing(
        &mut self,
        sheet: &str,
        col: i32,
        count: i32,
        grow: Option<&str>,
    ) -> Result<()> {
        Self::check_count(count)?;
        Self::check_cell(1, col)?;
        let index = self.sheet_index(sheet)?;
        let mut next = self.tables.clone();
        for (key, t) in next.iter_mut().filter(|(_, t)| t.sheet == sheet) {
            let (_, _, left, right) = table_bounds(t);
            if grow == Some(key.as_str()) && col >= left && col <= right + 1 {
                let at = usize::try_from(col - left).unwrap_or(0);
                let mut seen: BTreeSet<String> =
                    t.columns.iter().map(|c| c.to_lowercase()).collect();
                let mut n = t.columns.len();
                for i in 0..count {
                    let label = loop {
                        n += 1;
                        let label = format!("Column{n}");
                        if seen.insert(label.to_lowercase()) {
                            break label;
                        }
                    };
                    t.columns
                        .insert(at + usize::try_from(i).unwrap_or(0), label);
                }
                if table_bounds(t).3 > MAX_COLUMN {
                    return Err(CalcError::Table(format!(
                        "table {} would run off the sheet",
                        t.name
                    )));
                }
                continue;
            }
            if col > left && col <= right {
                return Err(CalcError::Table(format!(
                    "this column is inside table {}; use Table, Resize to add columns",
                    t.name
                )));
            }
            if col <= left {
                t.left_col += count;
                if table_bounds(t).3 > MAX_COLUMN {
                    return Err(CalcError::Table(format!(
                        "table {} would run off the sheet",
                        t.name
                    )));
                }
            }
        }
        self.model
            .insert_columns(index, col, count)
            .map_err(engine)?;
        self.tables = next;
        self.write_headings(sheet)?;
        self.after_shift(sheet, (Axis::Columns, col, count), |a| {
            Some(CellAddress {
                col: if a.col >= col { a.col + count } else { a.col },
                ..a.clone()
            })
        })
    }

    /// Deletes columns `col..col+count`, which may not cut through a table.
    ///
    /// # Errors
    /// Unknown sheet, a count out of range, or a table in the way.
    pub fn delete_columns(&mut self, sheet: &str, col: i32, count: i32) -> Result<()> {
        self.delete_columns_shrinking(sheet, col, count, None)
    }

    /// [`Self::delete_columns`]; columns inside table `shrink` (by key)
    /// leave that table.
    fn delete_columns_shrinking(
        &mut self,
        sheet: &str,
        col: i32,
        count: i32,
        shrink: Option<&str>,
    ) -> Result<()> {
        Self::check_count(count)?;
        Self::check_cell(1, col)?;
        let index = self.sheet_index(sheet)?;
        let end = col + count - 1;
        let mut next = self.tables.clone();
        for (key, t) in next.iter_mut().filter(|(_, t)| t.sheet == sheet) {
            let (_, _, left, right) = table_bounds(t);
            if shrink == Some(key.as_str()) && col >= left && end <= right {
                let from = usize::try_from(col - left).unwrap_or(0);
                let to = usize::try_from(end - left + 1).unwrap_or(0);
                t.columns.drain(from..to);
                continue;
            }
            if col <= right && end >= left {
                return Err(CalcError::Table(format!(
                    "these columns include table {}; use Table, Resize or delete the table",
                    t.name
                )));
            }
            if end < left {
                t.left_col -= count;
            }
        }
        self.keep_merged_content(sheet, true, col, end)?;
        self.model
            .delete_columns(index, col, count)
            .map_err(engine)?;
        self.tables = next;
        self.write_headings(sheet)?;
        self.after_shift(sheet, (Axis::Columns, col, -count), |a| {
            if a.col < col {
                Some(a.clone())
            } else if a.col <= end {
                None
            } else {
                Some(CellAddress {
                    col: a.col - count,
                    ..a.clone()
                })
            }
        })
    }

    /// Column widths in pixels (0 when hidden).
    ///
    /// # Errors
    /// Unknown sheet.
    pub fn column_widths(&self, sheet: &str, cols: &[i32]) -> Result<Vec<f64>> {
        let index = self.sheet_index(sheet)?;
        cols.iter()
            .map(|c| self.model.get_column_width(index, *c).map_err(engine))
            .collect()
    }

    /// Whether a row is hidden.
    #[must_use]
    pub fn is_row_hidden(&self, sheet: &str, row: i32) -> bool {
        self.sheet_index(sheet)
            .ok()
            .and_then(|i| self.model.is_row_hidden(i, row).ok())
            .unwrap_or(false)
    }

    /// Whether a column is hidden.
    #[must_use]
    pub fn is_column_hidden(&self, sheet: &str, col: i32) -> bool {
        self.sheet_index(sheet)
            .ok()
            .and_then(|i| self.model.is_column_hidden(i, col).ok())
            .unwrap_or(false)
    }

    /// Sets column widths in pixels (10 to 800).
    ///
    /// # Errors
    /// Unknown sheet or a width out of range.
    pub fn set_column_width(&mut self, sheet: &str, from: i32, to: i32, width: f64) -> Result<()> {
        let index = self.sheet_index(sheet)?;
        if !(10.0..=800.0).contains(&width) || to - from > 1_000 || from < 1 || to > MAX_COLUMN {
            return Err(CalcError::Cell("widths run from 10 to 800 pixels".into()));
        }
        for c in from..=to {
            self.model
                .set_column_width(index, c, width)
                .map_err(engine)?;
        }
        Ok(())
    }

    /// Sets row heights in pixels (8 to 400).
    ///
    /// # Errors
    /// Unknown sheet or a height out of range.
    pub fn set_row_height(&mut self, sheet: &str, from: i32, to: i32, height: f64) -> Result<()> {
        let index = self.sheet_index(sheet)?;
        if !(8.0..=400.0).contains(&height) || to - from > 10_000 || from < 1 || to > MAX_ROW {
            return Err(CalcError::Cell("heights run from 8 to 400 pixels".into()));
        }
        for r in from..=to {
            self.model
                .set_row_height(index, r, height)
                .map_err(engine)?;
        }
        Ok(())
    }

    /// Hides or shows rows or columns.
    ///
    /// # Errors
    /// Unknown sheet or too many at once.
    pub fn set_hidden(
        &mut self,
        sheet: &str,
        columns: bool,
        from: i32,
        to: i32,
        hidden: bool,
    ) -> Result<()> {
        let index = self.sheet_index(sheet)?;
        if from < 1 || to < from || to - from > 10_000 {
            return Err(CalcError::Cell(
                "hide or show up to 10,000 at a time".into(),
            ));
        }
        for n in from..=to {
            if columns {
                Self::check_cell(1, n)?;
                self.model
                    .set_column_hidden(index, n, hidden)
                    .map_err(engine)?;
            } else {
                Self::check_cell(n, 1)?;
                self.model
                    .set_row_hidden(index, n, hidden)
                    .map_err(engine)?;
            }
        }
        Ok(())
    }

    // ----- formats ----------------------------------------------------------------

    /// Applies a format to every cell in a range.
    ///
    /// # Errors
    /// Unknown sheet, too many cells, or a bad value.
    pub fn format_range(
        &mut self,
        sheet: &str,
        range: CellRange,
        change: &FormatChange,
    ) -> Result<()> {
        let range = range.check()?;
        if range.cells() > MAX_STYLE_CELLS {
            return Err(CalcError::Cell(format!(
                "format at most {MAX_STYLE_CELLS} cells at a time"
            )));
        }
        let index = self.sheet_index(sheet)?;
        let fmt = match change {
            FormatChange::NumberFormat(f) => {
                let f = number_format_preset(f).map_or_else(|| f.trim().to_owned(), str::to_owned);
                if f.is_empty() || f.chars().count() > 100 || f.chars().any(char::is_control) {
                    return Err(CalcError::Cell(
                        "a number format has 1 to 100 characters".into(),
                    ));
                }
                Some(f)
            }
            _ => None,
        };
        if let FormatChange::Border(b) = change {
            return self.border_range(index, range, b);
        }
        if let FormatChange::Fill(Some(c)) | FormatChange::TextColor(Some(c)) = change
            && !is_hex_colour(c)
        {
            return Err(CalcError::Cell("colours are written #RRGGBB".into()));
        }
        let align = match change {
            FormatChange::Align(a) => Some(alignment(a)?),
            _ => None,
        };
        let valign = match change {
            FormatChange::Vertical(v) => Some(vertical(v)?),
            _ => None,
        };
        for row in range.top..=range.bottom {
            for col in range.left..=range.right {
                let mut style: Style = self
                    .model
                    .get_style_for_cell(index, row, col)
                    .map_err(engine)?;
                match change {
                    FormatChange::NumberFormat(_) => {
                        if let Some(f) = &fmt {
                            style.num_fmt.clone_from(f);
                        }
                    }
                    FormatChange::Decimals(by) => {
                        style.num_fmt = shift_decimals(&style.num_fmt, (*by).signum());
                    }
                    FormatChange::Bold(b) => style.font.b = *b,
                    FormatChange::Italic(i) => style.font.i = *i,
                    FormatChange::Fill(c) => style.fill.color = colour(c.as_deref()),
                    FormatChange::TextColor(c) => style.font.color = colour(c.as_deref()),
                    FormatChange::Vertical(_) => {
                        let mut a = style.alignment.clone().unwrap_or_default();
                        if let Some(v) = &valign {
                            a.vertical = v.clone();
                        }
                        style.alignment = Some(a);
                    }
                    FormatChange::Border(_) => {}
                    FormatChange::Align(_) => {
                        let mut a = style.alignment.clone().unwrap_or_default();
                        if let Some(h) = &align {
                            a.horizontal = h.clone();
                        }
                        style.alignment = Some(a);
                    }
                }
                self.model
                    .set_cell_style(index, row, col, &style)
                    .map_err(engine)?;
            }
        }
        Ok(())
    }

    /// Sets a cell's whole look at once (a pasted cell), and its number
    /// format when given.
    ///
    /// # Errors
    /// Unknown sheet, a cell off the sheet, or a bad colour or alignment.
    pub fn set_look(
        &mut self,
        sheet: &str,
        row: i32,
        col: i32,
        look: &CellLook,
        number_format: Option<&str>,
    ) -> Result<()> {
        let index = self.sheet_index(sheet)?;
        Self::check_cell(row, col)?;
        let mut style: Style = self
            .model
            .get_style_for_cell(index, row, col)
            .map_err(engine)?;
        style.font.b = look.bold;
        style.font.i = look.italic;
        if [&look.fill, &look.color]
            .into_iter()
            .flatten()
            .any(|c| !is_hex_colour(c))
        {
            return Err(CalcError::Cell("colours are written #RRGGBB".into()));
        }
        if look.fill.is_some() {
            style.fill.color = colour(look.fill.as_deref());
        }
        if look.color.is_some() {
            style.font.color = colour(look.color.as_deref());
        }
        if let Some(b) = &look.borders {
            set_borders(&mut style, b)?;
        }
        if let Some(v) = &look.valign {
            let mut alignment_of = style.alignment.clone().unwrap_or_default();
            alignment_of.vertical = vertical(v)?;
            style.alignment = Some(alignment_of);
        }
        if let Some(a) = &look.align {
            let mut alignment_of = style.alignment.clone().unwrap_or_default();
            alignment_of.horizontal = alignment(a)?;
            style.alignment = Some(alignment_of);
        }
        if let Some(f) = number_format {
            f.clone_into(&mut style.num_fmt);
        }
        self.model
            .set_cell_style(index, row, col, &style)
            .map_err(engine)
    }

    /// How a cell looks (bold, italic, colours, alignment, borders).
    #[must_use]
    pub fn look(&self, sheet: &str, row: i32, col: i32) -> CellLook {
        let Ok(index) = self.sheet_index(sheet) else {
            return CellLook::default();
        };
        let Ok(Some(style)) = self.model.get_cell_style_or_none(index, row, col) else {
            return CellLook::default();
        };
        CellLook {
            bold: style.font.b,
            italic: style.font.i,
            fill: colour_hex(&style.fill.color),
            align: style.alignment.as_ref().and_then(|a| match a.horizontal {
                HorizontalAlignment::Left => Some("left".to_owned()),
                HorizontalAlignment::Center | HorizontalAlignment::CenterContinuous => {
                    Some("center".to_owned())
                }
                HorizontalAlignment::Right => Some("right".to_owned()),
                _ => None,
            }),
            color: colour_hex(&style.font.color),
            valign: vertical_word(&style),
            borders: borders_of(&style),
        }
    }

    /// A cell's number format code.
    #[must_use]
    pub fn number_format(&self, sheet: &str, row: i32, col: i32) -> String {
        self.sheet_index(sheet)
            .ok()
            .and_then(|i| self.model.get_style_for_cell(i, row, col).ok())
            .map_or_else(|| "general".to_owned(), |s| s.num_fmt)
    }

    /// Whether a cell's number format shows a number as a date or time.
    #[must_use]
    pub fn shows_date(&self, sheet: &str, row: i32, col: i32) -> bool {
        is_date_format(&self.number_format(sheet, row, col))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::CellInput as I;

    fn book() -> CalcWorkbook {
        let mut b = CalcWorkbook::new();
        b.add_sheet("Data").unwrap();
        b.create_table(
            TableSpec {
                name: "Loans".into(),
                sheet: "Data".into(),
                header_row: 2,
                left_col: 2,
                columns: vec!["Branch".into(), "Principal".into()],
            },
            vec![
                vec![I::Text("Dhaka".into()), I::Number(100.0)],
                vec![I::Text("Sylhet".into()), I::Number(50.0)],
            ],
        )
        .unwrap();
        b.set_cell("Sheet1", 1, 1, I::Formula("=SUM(Loans[Principal])".into()))
            .unwrap();
        b.set_cell("Sheet1", 2, 1, I::Formula("=Data!C3*2".into()))
            .unwrap();
        b.evaluate();
        b
    }

    fn num(b: &CalcWorkbook, s: &str, r: i32, c: i32) -> f64 {
        match b.value(s, r, c).unwrap() {
            CalcValue::Number(n) => n,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn date_formats_are_told_from_others() {
        for code in ["dd-mmm-yyyy", "[$-409]d/m/yy", "hh:mm", "\"on\" yyyy"] {
            assert!(is_date_format(code), "{code}");
        }
        for code in [
            "general",
            "#,##0.00",
            "0%",
            "[Red]0",
            "0 \"days\"",
            "0\\d",
            "\"৳\"#,##0",
        ] {
            assert!(!is_date_format(code), "{code}");
        }
    }

    #[test]
    fn snapshot_and_restore_undo_everything() {
        let mut b = book();
        let snap = b.snapshot();
        b.rename_table("Loans", "Credit").unwrap();
        b.set_cell("Sheet1", 5, 5, I::Number(9.0)).unwrap();
        b.restore(&snap).unwrap();
        assert!(b.table("Loans").is_some());
        assert!(b.table("Credit").is_none());
        assert_eq!(b.formula("Sheet1", 1, 1), Some("=SUM(Loans[Principal])"));
        assert!(matches!(b.value("Sheet1", 5, 5).unwrap(), CalcValue::Empty));
        assert!((num(&b, "Sheet1", 1, 1) - 150.0).abs() < 1e-9);
    }

    #[test]
    fn batched_cells_and_header_guard() {
        let mut b = book();
        b.set_cells(
            "Sheet1",
            4,
            1,
            vec![
                vec![I::Number(1.0), I::Number(2.0)],
                vec![I::Formula("=A4+B4".into()), I::Empty],
            ],
        )
        .unwrap();
        b.evaluate();
        assert!((num(&b, "Sheet1", 5, 1) - 3.0).abs() < 1e-9);
        assert!(
            b.set_cells("Data", 2, 2, vec![vec![I::Text("x".into())]])
                .is_err()
        );
        let big = vec![vec![I::Number(1.0); 101]; 100];
        assert!(b.set_cells("Sheet1", 1, 1, big).is_err());
        b.clear_range(
            "Data",
            CellRange {
                top: 1,
                left: 1,
                bottom: 10,
                right: 10,
            },
        )
        .unwrap();
        assert_eq!(b.formatted("Data", 2, 2).unwrap(), "Branch");
        assert!(matches!(b.value("Data", 3, 3).unwrap(), CalcValue::Empty));
    }

    #[test]
    fn rename_and_delete_tables() {
        let mut b = book();
        assert!(b.rename_table("Loans", "A1").is_err());
        assert!(b.rename_table("Loans", "ঋণ").is_err());
        b.rename_table("Loans", "Credit").unwrap();
        assert_eq!(b.formula("Sheet1", 1, 1), Some("=SUM(Credit[Principal])"));
        b.evaluate();
        assert!((num(&b, "Sheet1", 1, 1) - 150.0).abs() < 1e-9);
        assert_eq!(
            b.formulas_using(Rename::Table {
                old: "credit",
                new: ""
            })
            .len(),
            1
        );
        b.delete_table("Credit", false).unwrap();
        assert_eq!(b.broken_formulas().len(), 1);
        assert!(matches!(b.value("Data", 2, 2).unwrap(), CalcValue::Empty));
    }

    #[test]
    fn convert_to_range_keeps_formulas_working() {
        let mut b = book();
        b.convert_table_to_range("Loans").unwrap();
        b.evaluate();
        assert!(b.table("Loans").is_none());
        assert!(b.broken_formulas().is_empty());
        assert!((num(&b, "Sheet1", 1, 1) - 150.0).abs() < 1e-9);
    }

    #[test]
    fn tables_from_ranges_and_blank() {
        let mut b = CalcWorkbook::new();
        b.set_cells(
            "Sheet1",
            1,
            1,
            vec![
                vec![I::Text("Name".into()), I::Text("Amount".into())],
                vec![I::Text("a".into()), I::Number(3.0)],
            ],
        )
        .unwrap();
        let name = b.next_table_name();
        assert_eq!(name, "Table1");
        b.create_table_from_range(
            "Sheet1",
            CellRange {
                top: 1,
                left: 1,
                bottom: 2,
                right: 2,
            },
            &name,
            true,
        )
        .unwrap();
        assert_eq!(b.table("table1").unwrap().columns, ["Name", "Amount"]);
        assert_eq!(b.next_table_name(), "Table2");
        b.set_cells("Sheet1", 10, 1, vec![vec![I::Number(5.0)]])
            .unwrap();
        b.create_table_from_range("Sheet1", CellRange::cell(10, 1), "Small", false)
            .unwrap();
        let t = b.table("Small").unwrap();
        assert_eq!((t.header_row, t.rows), (10, 1));
        assert!((num(&b, "Sheet1", 11, 1) - 5.0).abs() < 1e-9);
        assert!(b.create_blank_table("Sheet1", 1, 1, "Blank", 2, 2).is_err());
        b.create_blank_table("Sheet1", 20, 1, "Blank", 3, 4)
            .unwrap();
        assert_eq!(b.table("Blank").unwrap().columns.len(), 3);
        b.resize_table("Blank", 6, 4).unwrap();
        let t = b.table("Blank").unwrap();
        assert_eq!((t.rows, t.columns.len()), (6, 4));
        assert!(b.resize_table("Blank", 6, 0).is_err());
    }

    #[test]
    fn sheets_rename_delete_duplicate_move() {
        let mut b = book();
        b.rename_sheet("Data", "Loan book").unwrap();
        assert_eq!(b.formula("Sheet1", 2, 1), Some("='Loan book'!C3*2"));
        assert_eq!(b.table("Loans").unwrap().sheet, "Loan book");
        b.evaluate();
        assert!((num(&b, "Sheet1", 2, 1) - 200.0).abs() < 1e-9);
        assert!(b.rename_sheet("Loan book", "Sheet1").is_err());
        let copy = b.duplicate_sheet("Sheet1").unwrap();
        assert!(b.sheet_names().contains(&copy));
        b.move_sheet(&copy, -1).unwrap();
        assert_eq!(b.sheet_names()[0], copy);
        assert!(b.move_sheet(&copy, -1).is_err());
        let gone = b.delete_sheet("Loan book").unwrap();
        assert_eq!(gone, ["Loans"]);
        assert!(!b.broken_formulas().is_empty());
        b.delete_sheet(&copy).unwrap();
        assert!(b.delete_sheet("Sheet1").is_err());
        b.set_sheet_color("Sheet1", Some("#1f6feb")).unwrap();
        assert_eq!(
            b.sheet_layout("Sheet1").unwrap().color.as_deref(),
            Some("#1F6FEB")
        );
        assert!(b.set_sheet_color("Sheet1", Some("red")).is_err());
    }

    #[test]
    fn named_cells() {
        let mut b = book();
        b.define_name("CAR", None, "Data!$C$3").unwrap();
        assert!(b.define_name("car", None, "Data!$C$4").is_err());
        assert!(b.define_name("Loans", None, "Data!$C$4").is_err());
        assert!(b.define_name("TRUE", None, "Data!$C$4").is_err());
        assert!(b.define_name("X", None, "SUM(Data!C3)").is_err());
        b.set_cell("Sheet1", 3, 1, I::Formula("=CAR+1".into()))
            .unwrap();
        b.evaluate();
        assert!((num(&b, "Sheet1", 3, 1) - 101.0).abs() < 1e-9);
        // A live value of a named cell looks as the cell does.
        let format = FormatChange::NumberFormat("0.0%".into());
        b.format_range("Data", CellRange::cell(3, 3), &format)
            .unwrap();
        assert_eq!(b.resolve_references(&["car"]), [Some("10000.0%".into())]);
        assert_eq!(
            b.name_of("Data", CellRange::cell(3, 3)).as_deref(),
            Some("CAR")
        );
        assert_eq!(
            b.locate("Sheet1", "CAR").unwrap(),
            Location {
                sheet: "Data".into(),
                range: CellRange::cell(3, 3)
            }
        );
        assert_eq!(
            b.locate("Sheet1", "b2:c3").unwrap().range,
            CellRange {
                top: 2,
                left: 2,
                bottom: 3,
                right: 3
            }
        );
        assert_eq!(b.locate("Sheet1", "Loans").unwrap().range.bottom, 4);
        b.update_name("CAR", "Ratio", "Data!$C$4").unwrap();
        assert_eq!(b.formula("Sheet1", 3, 1), Some("=Ratio+1"));
        b.evaluate();
        assert!((num(&b, "Sheet1", 3, 1) - 51.0).abs() < 1e-9);
        b.delete_name("Ratio").unwrap();
        assert!(b.named_ranges().is_empty());
    }

    #[test]
    fn rows_and_columns_shift_tables_and_formulas() {
        let mut b = book();
        b.insert_rows("Data", 1, 2).unwrap();
        assert_eq!(b.table("Loans").unwrap().header_row, 4);
        assert_eq!(b.formula("Sheet1", 2, 1), Some("=Data!C5*2"));
        b.evaluate();
        assert!((num(&b, "Sheet1", 1, 1) - 150.0).abs() < 1e-9);
        assert!((num(&b, "Sheet1", 2, 1) - 200.0).abs() < 1e-9);
        // Inside the data: the table grows.
        b.insert_rows("Data", 6, 1).unwrap();
        assert_eq!(b.table("Loans").unwrap().rows, 3);
        b.delete_rows("Data", 6, 1).unwrap();
        assert_eq!(b.table("Loans").unwrap().rows, 2);
        assert!(b.delete_rows("Data", 4, 1).is_err());
        assert!(b.insert_columns("Data", 3, 1).is_err());
        b.insert_columns("Data", 1, 1).unwrap();
        assert_eq!(b.table("Loans").unwrap().left_col, 3);
        b.evaluate();
        assert!((num(&b, "Sheet1", 1, 1) - 150.0).abs() < 1e-9);
        assert!((num(&b, "Sheet1", 2, 1) - 200.0).abs() < 1e-9);
        assert!(b.delete_columns("Data", 3, 1).is_err());
        b.delete_columns("Data", 1, 1).unwrap();
        assert_eq!(b.table("Loans").unwrap().left_col, 2);
        // Formulas below deleted rows move up.
        b.insert_rows("Sheet1", 1, 1).unwrap();
        assert_eq!(b.formula("Sheet1", 2, 1), Some("=SUM(Loans[Principal])"));
        b.set_freeze("Sheet1", 1, 1).unwrap();
        assert_eq!(b.sheet_layout("Sheet1").unwrap().frozen_rows, 1);
    }

    #[test]
    fn table_rows_and_columns_from_the_pages() {
        let mut b = book();
        // A row after the last data row joins the table.
        b.insert_table_rows("Loans", 3, 1).unwrap();
        assert_eq!(b.table("Loans").unwrap().rows, 3);
        b.set_cell("Data", 5, 3, I::Number(25.0)).unwrap();
        b.evaluate();
        assert!((num(&b, "Sheet1", 1, 1) - 175.0).abs() < 1e-9);
        // Above the first data row: the old first row moves down.
        b.insert_table_rows("Loans", 1, 1).unwrap();
        assert_eq!(b.table("Loans").unwrap().rows, 4);
        assert_eq!(b.formula("Sheet1", 2, 1), Some("=Data!C4*2"));
        assert!(b.insert_table_rows("Loans", 6, 1).is_err());
        b.delete_table_rows("Loans", 1, 1).unwrap();
        assert_eq!(b.table("Loans").unwrap().rows, 3);
        assert!(b.delete_table_rows("Loans", 4, 1).is_err());
        // A column between the two: named, and the second moves right.
        b.insert_table_columns("Loans", 1, 1).unwrap();
        let t = b.table("Loans").unwrap().clone();
        assert_eq!(t.columns, ["Branch", "Column3", "Principal"]);
        assert_eq!(t.left_col, 2);
        assert_eq!(b.formatted("Data", 2, 3).unwrap(), "Column3");
        b.evaluate();
        assert!((num(&b, "Sheet1", 1, 1) - 175.0).abs() < 1e-9);
        assert_eq!(b.formula("Sheet1", 2, 1), Some("=Data!D3*2"));
        // At the left edge and the right end.
        b.insert_table_columns("Loans", 0, 1).unwrap();
        b.insert_table_columns("Loans", 4, 1).unwrap();
        let t = b.table("Loans").unwrap().clone();
        assert_eq!(
            t.columns,
            ["Column4", "Branch", "Column3", "Principal", "Column5"]
        );
        assert_eq!(t.left_col, 2);
        assert!(b.insert_table_columns("Loans", 6, 1).is_err());
        // Deleting columns; the last one stays.
        b.delete_table_columns("Loans", 0, 1).unwrap();
        b.delete_table_columns("Loans", 1, 1).unwrap();
        b.delete_table_columns("Loans", 2, 1).unwrap();
        let t = b.table("Loans").unwrap().clone();
        assert_eq!(t.columns, ["Branch", "Principal"]);
        b.evaluate();
        assert!((num(&b, "Sheet1", 1, 1) - 175.0).abs() < 1e-9);
        assert!(b.delete_table_columns("Loans", 0, 2).is_err());
        assert!(b.insert_table_rows("Nope", 1, 1).is_err());
    }

    #[test]
    fn formats_and_looks() {
        let mut b = book();
        let r = CellRange::cell(3, 3);
        b.format_range("Data", r, &FormatChange::NumberFormat("thousands".into()))
            .unwrap();
        b.set_cell("Data", 3, 3, I::Number(1234.6)).unwrap();
        assert_eq!(b.formatted("Data", 3, 3).unwrap(), "1,235");
        b.format_range("Data", r, &FormatChange::Decimals(1))
            .unwrap();
        assert_eq!(b.number_format("Data", 3, 3), "#,##0.0");
        b.format_range("Data", r, &FormatChange::Bold(true))
            .unwrap();
        b.format_range("Data", r, &FormatChange::Fill(Some("#FFF2CC".into())))
            .unwrap();
        b.format_range("Data", r, &FormatChange::Align("center".into()))
            .unwrap();
        let look = b.look("Data", 3, 3);
        assert!(look.bold && !look.italic);
        assert_eq!(look.fill.as_deref(), Some("#FFF2CC"));
        assert_eq!(look.align.as_deref(), Some("center"));
        assert!(
            b.format_range("Data", r, &FormatChange::Fill(Some("x".into())))
                .is_err()
        );
        // Formats survive a save.
        let bytes = b.to_xlsx().unwrap();
        let back = CalcWorkbook::from_xlsx(&bytes).unwrap();
        assert!(back.look("Data", 3, 3).bold);
        assert_eq!(shift_decimals("general", 1), "0.0");
        assert_eq!(shift_decimals("0.00%", -1), "0.0%");
        assert_eq!(shift_decimals("#,##0.00;(#,##0.00)", -2), "#,##0;(#,##0)");
    }

    #[test]
    fn named_cells_follow_inserted_and_deleted_rows() {
        let mut b = book();
        b.define_name("Top", None, "Data!$C$3").unwrap();
        b.define_name("Low", None, "Data!$C$4").unwrap();
        b.insert_rows("Data", 1, 2).unwrap();
        let refers = |b: &CalcWorkbook, n: &str| b.named(n).unwrap().refers_to;
        assert_eq!(refers(&b, "Top"), "Data!$C$5");
        b.delete_rows("Data", 6, 1).unwrap();
        assert!(refers(&b, "Low").contains("#REF!"), "{}", refers(&b, "Low"));
        assert_eq!(refers(&b, "Top"), "Data!$C$5");
        b.insert_columns("Data", 1, 1).unwrap();
        assert_eq!(refers(&b, "Top"), "Data!$D$5");
    }

    #[test]
    fn formulas_naming_what_is_not_here_are_refused() {
        let mut b = book();
        let set = |b: &mut CalcWorkbook, f: &str| {
            b.set_cells("Sheet1", 9, 1, vec![vec![I::Formula(f.into())]])
        };
        let err = set(&mut b, "=SUM(Deposits[Amount])")
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("No table called Deposits. Tables here: Loans."),
            "{err}"
        );
        let err = set(&mut b, "=SUM(Loans[Nope])").unwrap_err().to_string();
        assert!(
            err.contains("Table Loans has no column Nope. Its columns: Branch, Principal."),
            "{err}"
        );
        let err = set(&mut b, "=Nowhere!A1").unwrap_err().to_string();
        assert!(err.contains("No sheet called Nowhere."), "{err}");
        let err = set(&mut b, "=Rate*2").unwrap_err().to_string();
        assert!(err.contains("No named cell called Rate."), "{err}");
        assert!(b.formula("Sheet1", 9, 1).is_none());
        for ok in [
            "=SUM(loans[principal])",
            "=SUM(Loans[[#Totals],[Principal]])",
            "='Data'!$C$3+Data!C3:C4+$A1+A$1",
            "=SUM(Data!B:C)+SUM(Data!2:3)+TRUE",
            "=LET(x, 2, x*3)",
            "=IF(A1>2,\"Rate\",0)",
        ] {
            set(&mut b, ok).unwrap_or_else(|e| panic!("{ok}: {e}"));
        }
        b.define_name("Rate", None, "Data!$C$3").unwrap();
        set(&mut b, "=Rate*2").unwrap();
    }
}
