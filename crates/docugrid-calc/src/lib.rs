//! DocuGrid's calculation layer: IronCalc with live table references.
//!
//! Blueprint v2.2, Phase 2 (S11–S22): "IronCalc (`ironcalc_base` + custom
//! formula rewriter) ... Rewrites dynamic `Table[Column]` refs to exact A1
//! bounds before recalculation", with the 50k-row guardrail: anything bigger
//! has to be aggregated in the data engine before it reaches a calc table.
//!
//! [`CalcWorkbook`] keeps every formula as the user typed it. IronCalc only
//! ever sees the rewritten copy (see [`structref`]). When a table is
//! refreshed with a different number of rows, every formula is rewritten
//! again, so `SUM(Loans[Principal])` keeps covering exactly the loans.
//!
//! The workbook is saved as `model.xlsx` inside the `.dgd` container. The
//! source formulas and table layout travel in a very hidden `_DocuGrid`
//! sheet, so Excel opens the file with plain A1 formulas and DocuGrid gets
//! its structured references back on open.

pub mod borders;
pub mod clip;
pub mod edit;
pub mod merges;
pub mod moveref;
mod series;
mod settings;
mod shown;
pub mod structref;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use ironcalc_base::Model;
use ironcalc_base::cell::CellValue;
use ironcalc_base::types::{CellType, SheetState};
use serde::{Deserialize, Serialize};

pub use borders::{BorderChange, BorderEdges, CellBorders, CellEdge, LineStyle};
pub use clip::{CellClip, PasteMode};
pub use edit::{
    CalcSnapshot, CellLook, CellRange, FormatChange, Location, NamedRange, SheetLayout,
};
pub use merges::MergeChange;
pub use settings::SettingValues;
pub use structref::{CellContext, Rename, RewriteError, TableGeometry};

/// Most data rows a calc table may hold (blueprint: 50k-row guardrail).
pub const MAX_CALC_ROWS: usize = 50_000;
/// Most columns a calc table may hold.
pub const MAX_TABLE_COLUMNS: usize = 512;
/// Largest `model.xlsx` DocuGrid will open.
pub const MAX_XLSX_BYTES: usize = 64 * 1024 * 1024;
/// Excel's grid size.
pub const MAX_ROW: i32 = 1_048_576;
/// Excel's grid size.
pub const MAX_COLUMN: i32 = 16_384;

const META_SHEET: &str = "_DocuGrid";
/// Temporary sheet used while resolving Data Pill references.
const SCRATCH_SHEET: &str = "_DocuGridPills";
const META_CHUNK: usize = 30_000;
const META_VERSION: u32 = 1;

/// What went wrong.
#[derive(Debug, thiserror::Error)]
pub enum CalcError {
    /// The 50k-row guardrail.
    #[error(
        "{rows} rows is more than a calc table holds ({limit}); group or filter the data first"
    )]
    TooManyRows {
        /// Rows offered.
        rows: usize,
        /// The limit.
        limit: usize,
    },
    /// Invalid table definition.
    #[error("{0}")]
    Table(String),
    /// Invalid sheet or cell.
    #[error("{0}")]
    Cell(String),
    /// IronCalc refused something.
    #[error("calculation engine: {0}")]
    Engine(String),
    /// Reading or writing `.xlsx`.
    #[error("workbook file: {0}")]
    Xlsx(String),
}

type Result<T> = std::result::Result<T, CalcError>;

/// A value to put in a cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum CellInput {
    /// Clear the cell.
    Empty,
    /// A number.
    Number(f64),
    /// Text, kept as text even when it starts with `=`.
    Text(String),
    /// TRUE / FALSE.
    Bool(bool),
    /// A formula; a leading `=` is added when missing.
    Formula(String),
}

/// A calculated value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum CalcValue {
    /// Nothing.
    Empty,
    /// A number.
    Number(f64),
    /// Text.
    Text(String),
    /// TRUE / FALSE.
    Bool(bool),
    /// An error such as `#DIV/0!` or `#REF!`.
    Error(String),
}

/// Where a table sits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSpec {
    /// Table name (Excel rules: starts with a letter or `_`, no spaces).
    pub name: String,
    /// Sheet name.
    pub sheet: String,
    /// Header row (1-based).
    pub header_row: i32,
    /// First column (1-based).
    pub left_col: i32,
    /// Column names.
    pub columns: Vec<String>,
}

/// A cell address.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CellAddress {
    /// Sheet name.
    pub sheet: String,
    /// Row (1-based).
    pub row: i32,
    /// Column (1-based).
    pub col: i32,
}

#[derive(Debug, Serialize, Deserialize)]
struct Meta {
    version: u32,
    tables: Vec<TableGeometry>,
    formulas: Vec<(CellAddress, String)>,
}

/// A workbook with DocuGrid's tables and formula rewriting on top of IronCalc.
pub struct CalcWorkbook {
    model: Model<'static>,
    /// Keyed by lower-case name.
    tables: BTreeMap<String, TableGeometry>,
    /// Source formulas, as typed.
    formulas: BTreeMap<CellAddress, String>,
    /// Formulas that could not be rewritten, with the reason.
    broken: BTreeMap<CellAddress, RewriteError>,
    /// What `Settings[...]` stands for; not saved with the workbook.
    settings: SettingValues,
}

impl std::fmt::Debug for CalcWorkbook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CalcWorkbook")
            .field("sheets", &self.sheet_names())
            .field("tables", &self.tables.keys().collect::<Vec<_>>())
            .field("formulas", &self.formulas.len())
            .field("broken", &self.broken.len())
            .finish()
    }
}

fn engine(e: String) -> CalcError {
    CalcError::Engine(e)
}

/// Excel's rules for a table name.
fn check_table_name(name: &str) -> Result<()> {
    let bad = |why: &str| Err(CalcError::Table(format!("table name {name:?} {why}")));
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return bad("is empty");
    };
    if name.chars().count() > 255 {
        return bad("is longer than 255 characters");
    }
    if !(first.is_alphabetic() || first == '_' || first == '\\') {
        return bad("must start with a letter or underscore");
    }
    if !chars.all(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == '\\') {
        return bad("may only hold letters, digits, underscores and full stops");
    }
    let upper = name.to_uppercase();
    if upper == "R" || upper == "C" || looks_like_cell(&upper) || looks_like_r1c1(&upper) {
        return bad("looks like a cell reference");
    }
    Ok(())
}

/// "Tables here: A, B." with at most 20 names; `none` when there are none.
fn choices(lead: &str, names: &[String], none: &str) -> String {
    if names.is_empty() {
        return none.to_owned();
    }
    let shown: Vec<&str> = names.iter().take(20).map(String::as_str).collect();
    let more = names.len().saturating_sub(20);
    if more > 0 {
        format!("{lead}: {}, and {more} more.", shown.join(", "))
    } else {
        format!("{lead}: {}.", shown.join(", "))
    }
}

fn looks_like_cell(s: &str) -> bool {
    let letters = s.chars().take_while(char::is_ascii_uppercase).count();
    let rest = &s[letters..];
    (1..=3).contains(&letters) && !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

fn looks_like_r1c1(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('R') else {
        return false;
    };
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let rest = &rest[digits..];
    rest.is_empty()
        || rest
            .strip_prefix('C')
            .is_some_and(|c| c.chars().all(|ch| ch.is_ascii_digit()))
}

fn table_bounds(t: &TableGeometry) -> (i32, i32, i32, i32) {
    let last = t.header_row + t.rows.max(1) + i32::from(t.totals);
    (
        t.header_row,
        last,
        t.left_col,
        t.left_col + t.columns.len() as i32 - 1,
    )
}

fn overlaps(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 <= b.1 && b.0 <= a.1 && a.2 <= b.3 && b.2 <= a.3
}

/// Whether `s` may be used as a Data Pill reference: a table/column or A1
/// reference with no function calls, operators, quotes or line breaks.
/// Allowed: letters, digits, `_ . $ ! : , # @`, square brackets, spaces and
/// a single-quoted sheet name; at most 255 characters.
#[must_use]
pub fn is_pill_reference(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > 255 || s.starts_with('=') {
        return false;
    }
    let mut depth = 0i32;
    let mut in_quote = false;
    for c in s.chars() {
        if in_quote {
            if c == '\'' {
                in_quote = false;
            } else if c.is_control() {
                return false;
            }
            continue;
        }
        match c {
            '\'' => in_quote = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            c if c.is_alphanumeric() => {}
            '_' | '.' | '$' | '!' | ':' | ',' | '#' | '@' | ' ' => {}
            _ => return false,
        }
    }
    depth == 0 && !in_quote
}

fn with_equals(f: &str) -> String {
    let f = f.trim();
    if f.starts_with('=') {
        f.to_owned()
    } else {
        format!("={f}")
    }
}

impl Default for CalcWorkbook {
    fn default() -> Self {
        Self::new()
    }
}

impl CalcWorkbook {
    /// An empty workbook with one sheet, `Sheet1`.
    ///
    /// # Panics
    /// Never: the locale, time zone and language are fixed and valid.
    #[must_use]
    #[allow(clippy::expect_used)]
    pub fn new() -> Self {
        let model = Model::new_empty("model", "en", "UTC", "en")
            .expect("built-in locale, time zone and language");
        Self {
            model,
            tables: BTreeMap::new(),
            formulas: BTreeMap::new(),
            broken: BTreeMap::new(),
            settings: SettingValues::default(),
        }
    }

    /// Sheet names, in order.
    #[must_use]
    pub fn sheet_names(&self) -> Vec<String> {
        self.model
            .workbook
            .worksheets
            .iter()
            .filter(|w| w.name != META_SHEET)
            .map(|w| w.name.clone())
            .collect()
    }

    /// Whether a sheet is hidden in the Calc navigator.
    #[must_use]
    pub fn is_sheet_hidden(&self, sheet: &str) -> bool {
        self.model
            .workbook
            .worksheets
            .iter()
            .find(|w| w.name == sheet)
            .is_some_and(|w| w.state != SheetState::Visible)
    }

    /// Hides or shows a sheet (the scratch and metadata sheets cannot be
    /// reached).
    ///
    /// # Errors
    /// [`CalcError::Cell`] for an unknown or reserved sheet.
    pub fn set_sheet_hidden(&mut self, sheet: &str, hidden: bool) -> Result<()> {
        let index = self.sheet_index(sheet)?;
        let state = if hidden {
            SheetState::Hidden
        } else {
            SheetState::Visible
        };
        self.model.set_sheet_state(index, state).map_err(engine)
    }

    fn sheet_index(&self, sheet: &str) -> Result<u32> {
        if sheet == META_SHEET || sheet == SCRATCH_SHEET {
            return Err(CalcError::Cell(format!("{META_SHEET} is reserved")));
        }
        self.model
            .workbook
            .worksheets
            .iter()
            .position(|w| w.name == sheet)
            .and_then(|i| u32::try_from(i).ok())
            .ok_or_else(|| CalcError::Cell(format!("there is no sheet named {sheet:?}")))
    }

    /// Adds a sheet.
    pub fn add_sheet(&mut self, name: &str) -> Result<()> {
        if name.eq_ignore_ascii_case(META_SHEET) || name.eq_ignore_ascii_case(SCRATCH_SHEET) {
            return Err(CalcError::Cell(format!("{META_SHEET} is reserved")));
        }
        self.model.add_sheet(name).map_err(engine)
    }

    fn check_cell(row: i32, col: i32) -> Result<()> {
        if (1..=MAX_ROW).contains(&row) && (1..=MAX_COLUMN).contains(&col) {
            Ok(())
        } else {
            Err(CalcError::Cell(format!(
                "row {row}, column {col} is outside the sheet"
            )))
        }
    }

    fn write_raw(&mut self, sheet: u32, row: i32, col: i32, input: &CellInput) -> Result<()> {
        if self.is_covered(sheet, row, col) {
            return Self::write_covered(row, col, input);
        }
        match input {
            CellInput::Empty => self.model.set_user_input(sheet, row, col, String::new()),
            CellInput::Number(n) => self.model.update_cell_with_number(sheet, row, col, *n),
            CellInput::Text(t) => self.model.update_cell_with_text(sheet, row, col, t),
            CellInput::Bool(b) => self.model.update_cell_with_bool(sheet, row, col, *b),
            CellInput::Formula(f) => {
                self.model
                    .update_cell_with_formula(sheet, row, col, f.clone())
            }
        }
        .map_err(engine)
    }

    /// A cell under a merged cell holds nothing; emptying it is no change.
    fn write_covered(row: i32, col: i32, input: &CellInput) -> Result<()> {
        if *input == CellInput::Empty {
            return Ok(());
        }
        Err(CalcError::Cell(format!(
            "{} is part of a merged cell; type in its first cell, or unmerge it",
            CellRange::cell(row, col).a1()
        )))
    }

    /// Puts a value or formula in a cell.
    pub fn set_cell(&mut self, sheet: &str, row: i32, col: i32, input: CellInput) -> Result<()> {
        Self::check_cell(row, col)?;
        let index = self.sheet_index(sheet)?;
        if self.is_covered(index, row, col) {
            return Self::write_covered(row, col, &input);
        }
        let addr = CellAddress {
            sheet: sheet.to_owned(),
            row,
            col,
        };
        self.broken.remove(&addr);
        match input {
            CellInput::Formula(f) => {
                self.formulas.insert(addr.clone(), with_equals(&f));
                self.apply_formula(&addr, index)
            }
            other => {
                self.formulas.remove(&addr);
                self.write_raw(index, row, col, &other)
            }
        }
    }

    /// Rewrites one stored formula and hands it to IronCalc. A formula whose
    /// references no longer resolve becomes `=#REF!` and is listed in
    /// [`Self::broken_formulas`]; its source is kept so it heals when the
    /// table comes back.
    fn apply_formula(&mut self, addr: &CellAddress, index: u32) -> Result<()> {
        let Some(source) = self.formulas.get(addr) else {
            return Ok(());
        };
        let ctx = CellContext {
            sheet: &addr.sheet,
            row: addr.row,
            col: addr.col,
        };
        let tables = &self.tables;
        let rewritten = structref::rewrite(
            source,
            ctx,
            |name: &str| tables.get(&name.to_lowercase()),
            tables.values(),
            &self.settings,
        );
        let target = match rewritten {
            Ok(f) => {
                self.broken.remove(addr);
                f
            }
            Err(e) => {
                self.broken.insert(addr.clone(), e);
                "=#REF!".to_owned()
            }
        };
        if let Err(e) = self
            .model
            .update_cell_with_formula(index, addr.row, addr.col, target)
        {
            // IronCalc could not parse the rewritten formula: keep the source,
            // show #REF!, and report it.
            self.broken.insert(addr.clone(), RewriteError::Syntax(0));
            self.model
                .update_cell_with_formula(index, addr.row, addr.col, "=#REF!".to_owned())
                .map_err(engine)?;
            return Err(CalcError::Engine(e));
        }
        Ok(())
    }

    fn rewrite_all(&mut self) -> Result<()> {
        let addrs: Vec<CellAddress> = self.formulas.keys().cloned().collect();
        for addr in addrs {
            let index = self.sheet_index(&addr.sheet)?;
            // A formula IronCalc cannot parse is already reported in `broken`.
            let _ = self.apply_formula(&addr, index);
        }
        Ok(())
    }

    /// Defines a table and fills it. `rows` are the data rows, each as long
    /// as `spec.columns`.
    pub fn create_table(&mut self, spec: TableSpec, rows: Vec<Vec<CellInput>>) -> Result<()> {
        check_table_name(&spec.name)?;
        let key = spec.name.to_lowercase();
        if self.tables.contains_key(&key) {
            return Err(CalcError::Table(format!(
                "a table named {} already exists",
                spec.name
            )));
        }
        if spec.columns.is_empty() || spec.columns.len() > MAX_TABLE_COLUMNS {
            return Err(CalcError::Table(format!(
                "a table needs between 1 and {MAX_TABLE_COLUMNS} columns"
            )));
        }
        let mut seen = BTreeSet::new();
        for c in &spec.columns {
            if c.trim().is_empty() || !seen.insert(c.to_lowercase()) {
                return Err(CalcError::Table(format!(
                    "column names must be unique and not blank ({c:?})"
                )));
            }
        }
        self.sheet_index(&spec.sheet)?;
        Self::check_cell(spec.header_row, spec.left_col)?;
        let geometry = TableGeometry {
            name: spec.name.clone(),
            sheet: spec.sheet.clone(),
            header_row: spec.header_row,
            left_col: spec.left_col,
            columns: spec.columns.clone(),
            rows: 0,
            totals: false,
            source: None,
        };
        let (_, _, _, right) = table_bounds(&geometry);
        Self::check_cell(spec.header_row, right)?;
        Self::check_rows(&rows, geometry.columns.len())?;
        self.check_room(&geometry, rows.len(), None)?;
        self.tables.insert(key, geometry);
        self.tidy_merges(&spec.sheet)?;
        self.set_table_rows(&spec.name, rows)
    }

    fn check_rows(rows: &[Vec<CellInput>], width: usize) -> Result<()> {
        if rows.len() > MAX_CALC_ROWS {
            return Err(CalcError::TooManyRows {
                rows: rows.len(),
                limit: MAX_CALC_ROWS,
            });
        }
        if let Some(bad) = rows.iter().position(|r| r.len() != width) {
            return Err(CalcError::Table(format!(
                "row {} has {} values; the table has {width} columns",
                bad + 1,
                rows[bad].len()
            )));
        }
        Ok(())
    }

    fn check_room(&self, t: &TableGeometry, rows: usize, skip: Option<&str>) -> Result<()> {
        let mut g = t.clone();
        g.rows = i32::try_from(rows).unwrap_or(i32::MAX);
        let b = table_bounds(&g);
        if b.1 > MAX_ROW {
            return Err(CalcError::Table(format!(
                "table {} would run off the sheet",
                t.name
            )));
        }
        for (k, other) in &self.tables {
            if Some(k.as_str()) == skip || other.sheet != t.sheet {
                continue;
            }
            if overlaps(b, table_bounds(other)) {
                return Err(CalcError::Table(format!(
                    "table {} would overlap table {}",
                    t.name, other.name
                )));
            }
        }
        Ok(())
    }

    /// Replaces a table's data rows (a data refresh). The table grows or
    /// shrinks, and every formula that refers to it is rewritten.
    pub fn set_table_rows(&mut self, name: &str, rows: Vec<Vec<CellInput>>) -> Result<()> {
        let key = name.to_lowercase();
        let t = self
            .tables
            .get(&key)
            .cloned()
            .ok_or_else(|| CalcError::Table(format!("there is no table named {name}")))?;
        Self::check_rows(&rows, t.columns.len())?;
        self.check_room(&t, rows.len(), Some(&key))?;
        let index = self.sheet_index(&t.sheet)?;

        // Clear the old data rows (and their formulas) that will not be
        // overwritten.
        let first = t.header_row + 1;
        let old_last = t.header_row + t.rows;
        let new_last = t.header_row + rows.len() as i32;
        self.split_for_rows(index, &t, old_last, &rows)?;
        for row in (new_last + 1)..=old_last {
            for i in 0..t.columns.len() as i32 {
                let col = t.left_col + i;
                let addr = CellAddress {
                    sheet: t.sheet.clone(),
                    row,
                    col,
                };
                self.formulas.remove(&addr);
                self.broken.remove(&addr);
                self.model
                    .set_user_input(index, row, col, String::new())
                    .map_err(engine)?;
            }
        }

        let mut resized = t.clone();
        resized.rows = rows.len() as i32;
        self.tables.insert(key, resized);
        self.tidy_merges(&t.sheet)?;

        for (r, values) in rows.into_iter().enumerate() {
            let row = first + r as i32;
            for (i, v) in values.into_iter().enumerate() {
                let col = t.left_col + i as i32;
                let addr = CellAddress {
                    sheet: t.sheet.clone(),
                    row,
                    col,
                };
                self.broken.remove(&addr);
                match v {
                    CellInput::Formula(f) => {
                        self.formulas.insert(addr, with_equals(&f));
                    }
                    other => {
                        self.formulas.remove(&addr);
                        self.write_raw(index, row, col, &other)?;
                    }
                }
            }
        }
        self.rewrite_all()
    }

    /// Removes a table definition. Its cells stay; formulas that referred to
    /// it turn into `#REF!` until a table with that name comes back.
    pub fn drop_table(&mut self, name: &str) -> Result<()> {
        self.tables
            .remove(&name.to_lowercase())
            .ok_or_else(|| CalcError::Table(format!("there is no table named {name}")))?;
        self.rewrite_all()
    }

    /// Records which data pipeline fills a table (`None` to unlink it).
    ///
    /// # Errors
    /// [`CalcError::Table`] if there is no such table.
    pub fn set_table_source(&mut self, name: &str, source: Option<String>) -> Result<()> {
        let t = self
            .tables
            .get_mut(&name.to_lowercase())
            .ok_or_else(|| CalcError::Table(format!("there is no table named {name}")))?;
        t.source = source;
        Ok(())
    }

    /// Every table, ordered by name.
    pub fn tables(&self) -> impl Iterator<Item = &TableGeometry> {
        self.tables.values()
    }

    /// Resolves Data Pill references (`Capital[TierTotal]`,
    /// `Loans[[#Totals],[Principal]]`, `Summary!C2`) to formatted values.
    ///
    /// A reference is a structured or A1 reference to exactly one cell. It
    /// may not call functions or hold operators: anything outside
    /// [`is_pill_reference`] is refused without touching the engine. Each
    /// reference is evaluated in a scratch sheet that is removed again, so
    /// the workbook is left as it was. `None` marks a broken reference (it
    /// does not resolve, covers several cells, or evaluates to an error).
    pub fn resolve_references(&mut self, references: &[&str]) -> Vec<Option<String>> {
        let mut out = vec![None; references.len()];
        let mut wanted = Vec::new();
        for (i, reference) in references.iter().enumerate() {
            if !is_pill_reference(reference) {
                continue;
            }
            match self.setting_shown(reference) {
                Some(shown) => out[i] = shown,
                None => wanted.push(i),
            }
        }
        if wanted.is_empty() {
            return out;
        }
        if self.model.add_sheet(SCRATCH_SHEET).is_err() {
            return out;
        }
        let Some(index) = self
            .model
            .workbook
            .worksheets
            .iter()
            .position(|w| w.name == SCRATCH_SHEET)
            .and_then(|i| u32::try_from(i).ok())
        else {
            return out;
        };
        // Pass 1: only the size of each reference. A pill naming a huge
        // range (`Sheet1!A1:XFD1048576`) is never put in a cell, where the
        // engine would build every one of its cells (red-team finding).
        let tables = &self.tables;
        let mut sized = Vec::new();
        for (n, &i) in wanted.iter().enumerate() {
            let row = i32::try_from(n).unwrap_or(i32::MAX - 1) + 1;
            let ctx = CellContext {
                sheet: SCRATCH_SHEET,
                row,
                col: 1,
            };
            let src = references[i].trim();
            let Ok(value) = structref::rewrite(
                &format!("={src}"),
                ctx,
                |name: &str| tables.get(&name.to_lowercase()),
                tables.values(),
                &self.settings,
            ) else {
                continue;
            };
            let body = value.trim_start_matches('=').to_owned();
            let size = format!("=ROWS({body})*COLUMNS({body})");
            if self
                .model
                .update_cell_with_formula(index, row, 2, size)
                .is_ok()
            {
                sized.push((i, row, value));
            }
        }
        self.model.evaluate();
        // Pass 2: the value of each single-cell reference.
        let mut placed = Vec::new();
        for (i, row, value) in sized {
            let single = matches!(
                self.model.get_cell_value_by_index(index, row, 2),
                Ok(CellValue::Number(n)) if (n - 1.0).abs() < f64::EPSILON
            );
            if single
                && self
                    .model
                    .update_cell_with_formula(index, row, 1, value)
                    .is_ok()
            {
                placed.push((i, row));
            }
        }
        self.model.evaluate();
        for (i, row) in placed {
            let is_error = matches!(
                self.model.get_cell_type(index, row, 1),
                Ok(CellType::ErrorValue)
            );
            if is_error {
                continue;
            }
            // The engine carries a cell's number format along, but not
            // through a name: a named cell is shown as it looks itself.
            let named = Some(references[i].trim())
                .filter(|r| !r.contains(['!', '[']) && self.named(r).is_ok())
                .and_then(|r| self.locate("", r));
            out[i] = match named {
                Some(l) => self.formatted(&l.sheet, l.range.top, l.range.left).ok(),
                None => self.shown(index, row, 1).ok(),
            };
        }
        let _ = self.model.delete_sheet(index);
        self.model.evaluate();
        out
    }

    /// The numbers in one table column, in row order (text and empty cells
    /// are skipped). Used for live charts.
    pub fn column_numbers(&self, table: &str, column: &str) -> Result<Vec<Option<f64>>> {
        let t = self
            .table(table)
            .ok_or_else(|| CalcError::Table(format!("there is no table named {table}")))?;
        let lower = column.to_lowercase();
        let c = t
            .columns
            .iter()
            .position(|x| x.to_lowercase() == lower)
            .ok_or_else(|| {
                let here = choices("Its columns", &t.columns, "It has no columns.");
                CalcError::Table(format!("{table} has no column {column}. {here}"))
            })?;
        let col = t.left_col + i32::try_from(c).unwrap_or(0);
        let mut out = Vec::with_capacity(usize::try_from(t.rows).unwrap_or(0));
        for r in 0..t.rows {
            let row = t.header_row + 1 + r;
            out.push(match self.value(&t.sheet, row, col)? {
                CalcValue::Number(n) => Some(n),
                _ => None,
            });
        }
        Ok(out)
    }

    /// A table's current geometry.
    #[must_use]
    pub fn table(&self, name: &str) -> Option<&TableGeometry> {
        self.tables.get(&name.to_lowercase())
    }

    /// The first table, column, sheet or named cell that `formula` (a
    /// formula or Data Pill reference) names and this workbook does not
    /// have, as a short sentence that lists the ones it has (rule 3, gap fix
    /// 3). `None` when every name is known.
    #[must_use]
    pub fn name_problem(&self, formula: &str) -> Option<String> {
        use structref::UsedName;
        for used in structref::used_names(formula) {
            match used {
                UsedName::Table { name, columns } => {
                    if settings::is_settings(&name) {
                        continue;
                    }
                    let Some(t) = self.table(&name) else {
                        let names: Vec<String> =
                            self.tables.values().map(|t| t.name.clone()).collect();
                        return Some(format!(
                            "No table called {name}. {}",
                            choices("Tables here", &names, "There are no tables yet.")
                        ));
                    };
                    for c in columns {
                        if !t.columns.iter().any(|x| x.trim().eq_ignore_ascii_case(&c)) {
                            return Some(format!(
                                "Table {} has no column {c}. {}",
                                t.name,
                                choices("Its columns", &t.columns, "It has no columns.")
                            ));
                        }
                    }
                }
                UsedName::Sheet(sheet) => {
                    let sheets = self.sheet_names();
                    if !sheets.iter().any(|s| s.eq_ignore_ascii_case(&sheet)) {
                        return Some(format!(
                            "No sheet called {sheet}. {}",
                            choices("Sheets here", &sheets, "There are no sheets.")
                        ));
                    }
                }
                UsedName::Name(name) => {
                    let names: Vec<String> =
                        self.named_ranges().into_iter().map(|n| n.name).collect();
                    if !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
                        return Some(format!(
                            "No named cell called {name}. {}",
                            choices("Named cells here", &names, "There are no named cells.")
                        ));
                    }
                }
            }
        }
        None
    }

    /// The formula as the user wrote it.
    #[must_use]
    pub fn formula(&self, sheet: &str, row: i32, col: i32) -> Option<&str> {
        self.formulas
            .get(&CellAddress {
                sheet: sheet.to_owned(),
                row,
                col,
            })
            .map(String::as_str)
    }

    /// The formula IronCalc is evaluating (after rewriting).
    pub fn engine_formula(&self, sheet: &str, row: i32, col: i32) -> Result<Option<String>> {
        let index = self.sheet_index(sheet)?;
        self.model.get_cell_formula(index, row, col).map_err(engine)
    }

    /// Formulas that currently show `#REF!` because a reference broke.
    #[must_use]
    pub fn broken_formulas(&self) -> Vec<(CellAddress, String)> {
        self.broken
            .iter()
            .map(|(a, e)| (a.clone(), e.to_string()))
            .collect()
    }

    /// Recalculates everything.
    pub fn evaluate(&mut self) {
        self.model.evaluate();
    }

    /// A cell's calculated value.
    pub fn value(&self, sheet: &str, row: i32, col: i32) -> Result<CalcValue> {
        let index = self.sheet_index(sheet)?;
        let v = self
            .model
            .get_cell_value_by_index(index, row, col)
            .map_err(engine)?;
        let kind = self.model.get_cell_type(index, row, col).map_err(engine)?;
        Ok(match v {
            CellValue::None => CalcValue::Empty,
            CellValue::String(s) if kind == CellType::ErrorValue => CalcValue::Error(s),
            CellValue::String(s) => CalcValue::Text(s),
            CellValue::Number(n) => CalcValue::Number(n),
            CellValue::Boolean(b) => CalcValue::Bool(b),
        })
    }

    /// Every cell that holds a number or text, as its sheet, row, column and
    /// value.
    pub fn filled(&self) -> impl Iterator<Item = (&str, i32, i32, CalcValue)> {
        let sheets = self.model.workbook.worksheets.iter();
        sheets
            .filter(|s| s.name != META_SHEET)
            .flat_map(move |sheet| {
                let name = sheet.name.as_str();
                let cells = sheet.sheet_data.cells();
                cells.filter_map(move |(row, col, _)| match self.value(name, row, col) {
                    Ok(v @ (CalcValue::Number(_) | CalcValue::Text(_))) => {
                        Some((name, row, col, v))
                    }
                    _ => None,
                })
            })
    }

    /// The value as the cell's number format shows it.
    pub fn formatted(&self, sheet: &str, row: i32, col: i32) -> Result<String> {
        let index = self.sheet_index(sheet)?;
        self.shown(index, row, col)
    }

    /// The one place where a cell's value becomes the text that is shown.
    fn shown(&self, index: u32, row: i32, col: i32) -> Result<String> {
        let value = self.model.get_cell_value_by_index(index, row, col);
        if let CellValue::Number(n) = value.map_err(engine)? {
            let style = self.model.get_style_for_cell(index, row, col);
            return Ok(shown::number_text(n, &style.map_err(engine)?.num_fmt));
        }
        self.model
            .get_formatted_cell_value(index, row, col)
            .map_err(engine)
    }

    /// Function names used in formulas that IronCalc does not implement
    /// (they calculate as `#NAME?`). Covers DocuGrid's stored formulas and
    /// any other formula in the workbook, e.g. from an imported `.xlsx`.
    #[must_use]
    pub fn unsupported_functions(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let Ok(language) = ironcalc_base::language::get_language("en") else {
            return out;
        };
        let mut check = |formula: &str| {
            for name in structref::function_names(formula) {
                let bare = name
                    .trim_start_matches("_XLFN._XLWS.")
                    .trim_start_matches("_XLFN.")
                    .trim_start_matches("_XLWS.");
                if language.functions.lookup(bare).is_none() {
                    out.insert(bare.to_owned());
                }
            }
        };
        for f in self.formulas.values() {
            check(f);
        }
        for (i, sheet) in self.model.workbook.worksheets.iter().enumerate() {
            if sheet.name == META_SHEET {
                continue;
            }
            for (row, col, _) in sheet.sheet_data.cells() {
                let addr = CellAddress {
                    sheet: sheet.name.clone(),
                    row,
                    col,
                };
                if self.formulas.contains_key(&addr) {
                    continue;
                }
                if let Ok(Some(f)) = self.model.get_cell_formula(i as u32, row, col) {
                    check(&f);
                }
            }
        }
        out
    }

    fn write_meta(&mut self) -> Result<()> {
        let meta = Meta {
            version: META_VERSION,
            tables: self.tables.values().cloned().collect(),
            formulas: self
                .formulas
                .iter()
                .map(|(a, f)| (a.clone(), f.clone()))
                .collect(),
        };
        let json = serde_json::to_string(&meta).map_err(|e| CalcError::Xlsx(e.to_string()))?;
        self.remove_meta()?;
        self.model.add_sheet(META_SHEET).map_err(engine)?;
        let index = (self.model.workbook.worksheets.len() - 1) as u32;
        let chars: Vec<char> = json.chars().collect();
        for (n, chunk) in chars.chunks(META_CHUNK).enumerate() {
            let text: String = chunk.iter().collect();
            self.model
                .update_cell_with_text(index, n as i32 + 1, 1, &text)
                .map_err(engine)?;
        }
        self.model
            .set_sheet_state(index, SheetState::VeryHidden)
            .map_err(engine)
    }

    fn remove_meta(&mut self) -> Result<Option<String>> {
        let Some(i) = self
            .model
            .workbook
            .worksheets
            .iter()
            .position(|w| w.name == META_SHEET)
        else {
            return Ok(None);
        };
        let index = i as u32;
        let mut json = String::new();
        let mut row = 1;
        while let Ok(CellValue::String(s)) = self.model.get_cell_value_by_index(index, row, 1) {
            json.push_str(&s);
            row += 1;
        }
        self.model.delete_sheet(index).map_err(engine)?;
        Ok(Some(json))
    }

    /// Saves as `.xlsx` bytes (the `model.xlsx` part of a `.dgd`).
    pub fn to_xlsx(&mut self) -> Result<Vec<u8>> {
        self.write_meta()?;
        let out = ironcalc::export::save_xlsx_to_writer(&self.model, Cursor::new(Vec::new()))
            .map(Cursor::into_inner)
            .map_err(|e| CalcError::Xlsx(e.to_string()));
        self.remove_meta()?;
        borders::to_file(out?)
    }

    /// Opens `.xlsx` bytes: DocuGrid's own `model.xlsx`, or any workbook
    /// (then without tables or tracked formulas; its formulas are evaluated
    /// as IronCalc reads them).
    pub fn from_xlsx(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_XLSX_BYTES {
            return Err(CalcError::Xlsx(format!(
                "the workbook is larger than {} MiB",
                MAX_XLSX_BYTES / 1024 / 1024
            )));
        }
        let renamed = borders::from_file(bytes);
        let bytes = renamed.as_deref().unwrap_or(bytes);
        let workbook = ironcalc::import::load_from_xlsx_bytes(bytes, "model", "en", "UTC")
            .map_err(|e| CalcError::Xlsx(e.to_string()))?;
        let model = Model::from_workbook(workbook, "en").map_err(engine)?;
        let mut book = Self {
            model,
            tables: BTreeMap::new(),
            formulas: BTreeMap::new(),
            broken: BTreeMap::new(),
            settings: SettingValues::default(),
        };
        if let Some(json) = book.remove_meta()? {
            let meta: Meta = serde_json::from_str(&json)
                .map_err(|e| CalcError::Xlsx(format!("DocuGrid table data is damaged: {e}")))?;
            if meta.version != META_VERSION {
                return Err(CalcError::Xlsx(format!(
                    "DocuGrid table data version {} is not supported",
                    meta.version
                )));
            }
            for t in meta.tables {
                check_table_name(&t.name)?;
                book.sheet_index(&t.sheet)?;
                let rows = usize::try_from(t.rows).unwrap_or(usize::MAX);
                if rows > MAX_CALC_ROWS
                    || t.columns.is_empty()
                    || t.columns.len() > MAX_TABLE_COLUMNS
                {
                    return Err(CalcError::Xlsx(format!("table {} is damaged", t.name)));
                }
                Self::check_cell(t.header_row, t.left_col)?;
                book.check_room(&t, rows, None)?;
                book.tables.insert(t.name.to_lowercase(), t);
            }
            for (addr, f) in meta.formulas {
                Self::check_cell(addr.row, addr.col)?;
                book.sheet_index(&addr.sheet)?;
                book.formulas.insert(addr, f);
            }
            book.rewrite_all()?;
            for sheet in book.sheet_names() {
                book.tidy_merges(&sheet)?;
            }
        }
        book.evaluate();
        Ok(book)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn n(v: f64) -> CellInput {
        CellInput::Number(v)
    }
    fn t(v: &str) -> CellInput {
        CellInput::Text(v.into())
    }

    fn loans(rows: usize) -> Vec<Vec<CellInput>> {
        (0..rows)
            .map(|i| {
                vec![
                    t(&format!("B{}", i % 3)),
                    n((i + 1) as f64 * 100.0),
                    CellInput::Formula("=[@Principal]*0.1".into()),
                ]
            })
            .collect()
    }

    fn spec() -> TableSpec {
        TableSpec {
            name: "Loans".into(),
            sheet: "Data".into(),
            header_row: 1,
            left_col: 1,
            columns: vec!["Branch".into(), "Principal".into(), "Interest".into()],
        }
    }

    fn book() -> CalcWorkbook {
        let mut b = CalcWorkbook::new();
        b.add_sheet("Data").unwrap();
        b.create_table(spec(), loans(4)).unwrap();
        b.set_cell(
            "Sheet1",
            1,
            1,
            CellInput::Formula("SUM(Loans[Principal])".into()),
        )
        .unwrap();
        b.set_cell(
            "Sheet1",
            2,
            1,
            CellInput::Formula("=SUM(Loans[Interest])".into()),
        )
        .unwrap();
        b.set_cell("Sheet1", 3, 1, CellInput::Formula("=ROWS(Loans[])".into()))
            .unwrap();
        b.evaluate();
        b
    }

    fn close(v: CalcValue, want: f64) -> bool {
        matches!(v, CalcValue::Number(x) if (x - want).abs() < 1e-9)
    }

    #[test]
    fn table_references_follow_a_refresh() {
        let mut b = book();
        assert!(close(b.value("Sheet1", 1, 1).unwrap(), 1000.0));
        assert!(close(b.value("Sheet1", 2, 1).unwrap(), 100.0));
        assert_eq!(b.formula("Sheet1", 1, 1), Some("=SUM(Loans[Principal])"));
        let engine = b.engine_formula("Sheet1", 1, 1).unwrap().unwrap();
        assert!(engine.contains("$B$2:$B$5"), "{engine}");

        b.set_table_rows("loans", loans(10)).unwrap();
        b.evaluate();
        assert!(close(b.value("Sheet1", 1, 1).unwrap(), 5500.0));
        assert!(close(b.value("Sheet1", 3, 1).unwrap(), 10.0));

        // Shrinking clears the rows that fell off.
        b.set_table_rows("Loans", loans(2)).unwrap();
        b.evaluate();
        assert!(close(b.value("Sheet1", 1, 1).unwrap(), 300.0));
        assert_eq!(b.value("Data", 5, 2).unwrap(), CalcValue::Empty);
        assert_eq!(b.value("Data", 5, 3).unwrap(), CalcValue::Empty);
        assert!(b.broken_formulas().is_empty());
    }

    #[test]
    fn the_row_guardrail_holds() {
        let mut b = book();
        let err = b
            .set_table_rows("Loans", loans(MAX_CALC_ROWS + 1))
            .unwrap_err();
        assert!(matches!(
            err,
            CalcError::TooManyRows { rows, limit } if rows == MAX_CALC_ROWS + 1 && limit == MAX_CALC_ROWS
        ));
        // Nothing changed.
        assert_eq!(b.table("Loans").unwrap().rows, 4);
        b.set_table_rows("Loans", loans(MAX_CALC_ROWS)).unwrap();
        b.evaluate();
        assert!(close(
            b.value("Sheet1", 3, 1).unwrap(),
            MAX_CALC_ROWS as f64
        ));
    }

    #[test]
    fn text_is_never_run_as_a_formula() {
        let mut b = CalcWorkbook::new();
        b.set_cell("Sheet1", 1, 1, t("=1+1")).unwrap();
        b.evaluate();
        assert_eq!(
            b.value("Sheet1", 1, 1).unwrap(),
            CalcValue::Text("=1+1".into())
        );
        assert_eq!(b.engine_formula("Sheet1", 1, 1).unwrap(), None);
    }

    #[test]
    fn broken_references_show_ref_and_heal() {
        let mut b = book();
        b.set_cell(
            "Sheet1",
            4,
            1,
            CellInput::Formula("=SUM(Loans[Fees])".into()),
        )
        .unwrap();
        assert_eq!(b.broken_formulas().len(), 1);
        b.drop_table("Loans").unwrap();
        b.evaluate();
        assert_eq!(
            b.value("Sheet1", 1, 1).unwrap(),
            CalcValue::Error("#REF!".into())
        );
        // Three summary formulas, Fees, and the four [@Principal] cells.
        assert_eq!(b.broken_formulas().len(), 8);
        assert_eq!(b.formula("Sheet1", 1, 1), Some("=SUM(Loans[Principal])"));
        b.create_table(spec(), loans(3)).unwrap();
        b.evaluate();
        assert!(close(b.value("Sheet1", 1, 1).unwrap(), 600.0));
        let broken = b.broken_formulas();
        // Fees, plus the old fourth [@Principal] row now outside the table.
        assert!(
            broken.iter().any(|(_, why)| why.contains("Fees")),
            "{broken:?}"
        );
    }

    #[test]
    fn table_definitions_are_checked() {
        let mut b = book();
        let spec = |name: &str, row: i32| TableSpec {
            name: name.into(),
            sheet: "Data".into(),
            header_row: row,
            left_col: 2,
            columns: vec!["A".into()],
        };
        for bad in ["", "1x", "A1", "R1C1", "r", "has space", "loans"] {
            assert!(b.create_table(spec(bad, 20), vec![]).is_err(), "{bad}");
        }
        assert!(b.create_table(spec("Overlap", 3), vec![]).is_err());
        assert!(b.create_table(spec("Fine", 20), vec![vec![n(1.0)]]).is_ok());
        assert!(
            b.set_table_rows("Fine", vec![vec![n(1.0), n(2.0)]])
                .is_err()
        );
        let mut dup = spec("Dup", 30);
        dup.columns = vec!["A".into(), "a".into()];
        assert!(b.create_table(dup, vec![]).is_err());
        // Growing into another table is refused.
        assert!(b.set_table_rows("Loans", loans(30)).is_err());
        assert!(b.set_cell("Nope", 1, 1, n(1.0)).is_err());
        assert!(b.set_cell("Sheet1", 0, 1, n(1.0)).is_err());
        assert!(b.add_sheet("_DocuGrid").is_err());
    }

    /// The Formulas tab and the formula helper list every function from
    /// this table; each one must be a function the engine runs.
    #[test]
    fn the_function_library_lists_only_engine_functions() {
        let table = include_str!("../../../apps/desktop/frontend/src/functions.js");
        let language = ironcalc_base::language::get_language("en").unwrap();
        let mut names = 0;
        for line in table.lines().filter(|l| l.starts_with("  [\"")) {
            let list = line
                .split("\", \"")
                .nth(1)
                .unwrap()
                .trim_end_matches("\"],");
            for sig in list.split(';') {
                let name = &sig[..sig.find('(').unwrap()];
                assert!(
                    language.functions.lookup(name).is_some(),
                    "{name} is not an engine function"
                );
                names += 1;
            }
        }
        assert_eq!(names, 497);
    }

    #[test]
    fn unsupported_functions_are_reported() {
        let mut b = CalcWorkbook::new();
        b.set_cell(
            "Sheet1",
            1,
            1,
            CellInput::Formula("=SUM(1,2)+NOSUCHFN(3)".into()),
        )
        .unwrap();
        b.set_cell(
            "Sheet1",
            1,
            2,
            CellInput::Formula("=_xlfn.XLOOKUP(1,A1:A2,A1:A2)".into()),
        )
        .unwrap();
        let missing = b.unsupported_functions();
        assert!(missing.contains("NOSUCHFN"));
        assert!(!missing.contains("SUM"));
        assert!(!missing.contains("XLOOKUP"), "{missing:?}");
    }

    #[test]
    fn xlsx_round_trip_keeps_tables_and_source_formulas() {
        let mut b = book();
        b.set_cell("Sheet1", 5, 1, t("note")).unwrap();
        let bytes = b.to_xlsx().unwrap();
        assert!(!b.sheet_names().contains(&META_SHEET.to_owned()));
        let mut back = CalcWorkbook::from_xlsx(&bytes).unwrap();
        assert_eq!(
            back.sheet_names(),
            vec!["Sheet1".to_owned(), "Data".to_owned()]
        );
        assert!(close(back.value("Sheet1", 1, 1).unwrap(), 1000.0));
        assert_eq!(back.formula("Sheet1", 1, 1), Some("=SUM(Loans[Principal])"));
        assert_eq!(
            back.value("Sheet1", 5, 1).unwrap(),
            CalcValue::Text("note".into())
        );
        back.set_table_rows("Loans", loans(6)).unwrap();
        back.evaluate();
        assert!(close(back.value("Sheet1", 1, 1).unwrap(), 2100.0));
    }

    #[test]
    fn a_series_is_one_row_or_column_of_numbers() {
        let mut b = book();
        let all = b.series("Loans[Principal]").unwrap();
        assert_eq!(
            Some(all.len()),
            b.table("Loans").and_then(|t| usize::try_from(t.rows).ok())
        );
        for (col, input) in [(1, n(3.0)), (2, t("none")), (4, n(-1.5))] {
            b.set_cell("Sheet1", 9, col, input).unwrap();
        }
        b.evaluate();
        assert_eq!(b.series("Sheet1!A9:D9"), Some(vec![3.0, -1.5]));
        assert_eq!(b.series(" Sheet1!$D$9:$A$9 "), Some(vec![3.0, -1.5]));
        for broken in [
            "Sheet1!A9",          // one cell
            "Sheet1!B9:D9",       // one number
            "Sheet1!A8:D9",       // a block
            "Sheet1!A1:A1000000", // too long
            "Nope!A1:A9",
            "Loans[Nope]",
            "Loans[@Principal]",
            "A9:D9", // no sheet
            "SUM(Sheet1!A9:D9)",
        ] {
            assert_eq!(b.series(broken), None, "{broken}");
        }
    }

    #[test]
    fn plain_xlsx_without_docugrid_data_opens() {
        let mut b = CalcWorkbook::new();
        b.set_cell("Sheet1", 1, 1, n(2.0)).unwrap();
        b.set_cell("Sheet1", 1, 2, CellInput::Formula("=A1*21".into()))
            .unwrap();
        b.evaluate();
        let bytes = ironcalc::export::save_xlsx_to_writer(&b.model, Cursor::new(Vec::new()))
            .unwrap()
            .into_inner();
        let back = CalcWorkbook::from_xlsx(&bytes).unwrap();
        assert!(close(back.value("Sheet1", 1, 2).unwrap(), 42.0));
        assert!(back.table("Loans").is_none());
        assert!(CalcWorkbook::from_xlsx(b"not a zip").is_err());
    }

    #[test]
    fn pill_references_resolve_without_changing_the_book() {
        let mut b = book();
        let sheets_before = b.sheet_names().len();
        let got = b.resolve_references(&[
            "Loans[[#This Row],[Principal]]",
            "Data!B3",
            "SUM(Loans[Principal])",
            "Loans[Principal]",
            "Nope[X]",
            "Data!B2",
        ]);
        assert_eq!(got[0], None, "this-row has no row outside the table");
        assert_eq!(got[1].as_deref(), Some("200"));
        assert_eq!(got[2], None, "function calls are refused");
        assert_eq!(got[3], None, "a whole column is not one value");
        assert_eq!(got[4], None);
        assert_eq!(got[5].as_deref(), Some("100"));
        assert_eq!(b.sheet_names().len(), sheets_before);
    }

    #[test]
    fn a_pill_naming_a_whole_sheet_is_broken_not_built() {
        // Red-team finding: the engine used to build every cell of the
        // range before the size check ran.
        let mut b = book();
        let got = b.resolve_references(&["Data!A1:XFD1048576", "Data!B3", "Data!A:XFD"]);
        assert_eq!(got, vec![None, Some("200".to_owned()), None]);
    }

    #[test]
    fn pill_reference_charset() {
        assert!(is_pill_reference("Loans[Principal]"));
        assert!(is_pill_reference("'Q3 Data'!$B$2"));
        assert!(!is_pill_reference("SUM(A1)"));
        assert!(!is_pill_reference("A1+1"));
        assert!(!is_pill_reference("=A1"));
        assert!(!is_pill_reference("A1\"\""));
        assert!(!is_pill_reference("Loans[Principal"));
    }

    #[test]
    fn column_numbers_reads_a_table_column() {
        let b = book();
        let v = b.column_numbers("loans", "interest").unwrap();
        assert_eq!(v, vec![Some(10.0), Some(20.0), Some(30.0), Some(40.0)]);
        assert!(b.column_numbers("Loans", "Missing").is_err());
    }
}
