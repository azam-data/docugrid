//! The structured-reference rewriter (blueprint §3: "Rewrites dynamic
//! `Table[Column]` refs to exact A1 bounds before recalculation").
//!
//! DocuGrid keeps every formula as the user wrote it, e.g.
//! `=SUM(Loans[Principal])`, and gives IronCalc a rewritten copy with exact,
//! absolute, sheet-qualified A1 bounds, e.g. `=SUM('Data'!$C$2:$C$501)`.
//! When a table grows or shrinks (a data refresh), every stored formula is
//! rewritten again, so references always cover exactly the table's rows.
//!
//! Supported forms (Excel syntax, case-insensitive names):
//!
//! | Form | Meaning |
//! |---|---|
//! | `T[Col]`, `T[[Col]]` | the column's data rows |
//! | `T[[Col1]:[Col2]]` | several adjacent columns |
//! | `T[]`, `T[#Data]` | all data rows |
//! | `T[#All]`, `T[#Headers]`, `T[#Totals]` | with headers / header row / totals row |
//! | `T[[#Headers],[#Data],[Col]]` | combined specifiers |
//! | `T[@Col]`, `T[@[Col Name]]`, `T[[#This Row],[Col]]` | the cell in the formula's own row |
//! | `[@Col]`, `[Col]` | the same, inside the table itself |
//!
//! `Settings[Name]` is a document setting, not a table: see
//! [`crate::SettingValues`].
//!
//! Escapes in column names follow Excel: `'[`, `']`, `'#` and `''`.
//! Text in double quotes and quoted sheet names is copied untouched.

use std::fmt::Write as _;

use crate::settings::{SettingValues, is_settings};

/// A table's position, as the rewriter needs it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableGeometry {
    /// Table name.
    pub name: String,
    /// Sheet the table is on.
    pub sheet: String,
    /// Header row (1-based).
    pub header_row: i32,
    /// First column (1-based).
    pub left_col: i32,
    /// Column names, in order.
    pub columns: Vec<String>,
    /// Data rows (0 is allowed; references then cover one empty row).
    pub rows: i32,
    /// Whether a totals row follows the data.
    pub totals: bool,
    /// Data pipeline that fills the table ("Send to Calc Table"); Refresh
    /// All re-runs it. `None` for tables typed in by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl TableGeometry {
    fn first_data_row(&self) -> i32 {
        self.header_row + 1
    }
    fn last_data_row(&self) -> i32 {
        self.header_row + self.rows.max(1)
    }
    fn totals_row(&self) -> Option<i32> {
        self.totals.then(|| self.last_data_row() + 1)
    }
    fn column_index(&self, name: &str) -> Option<i32> {
        let lower = name.to_lowercase();
        self.columns
            .iter()
            .position(|c| c.to_lowercase() == lower)
            .and_then(|i| i32::try_from(i).ok())
            .map(|i| self.left_col + i)
    }
    /// Whether a cell lies in the table's data rows.
    #[must_use]
    pub fn contains_data_cell(&self, sheet: &str, row: i32, col: i32) -> bool {
        sheet == self.sheet
            && (self.first_data_row()..=self.last_data_row()).contains(&row)
            && (self.left_col..self.left_col + self.columns.len() as i32).contains(&col)
    }
}

/// Where the formula lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellContext<'a> {
    /// Sheet name.
    pub sheet: &'a str,
    /// Row (1-based).
    pub row: i32,
    /// Column (1-based).
    pub col: i32,
}

/// Why a formula could not be rewritten.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RewriteError {
    /// No table with this name.
    #[error("there is no table named {0}")]
    UnknownTable(String),
    /// The document has no setting of this name.
    #[error("this document has no setting named {0}")]
    UnknownSetting(String),
    /// No such column in the table.
    #[error("table {table} has no column {column}")]
    UnknownColumn {
        /// Table.
        table: String,
        /// Column.
        column: String,
    },
    /// `[#This Row]` / `@` used outside the table's data rows.
    #[error("{0}[@...] only works in a row of that table")]
    ThisRowOutside(String),
    /// `[#Totals]` on a table without a totals row.
    #[error("table {0} has no totals row")]
    NoTotals(String),
    /// Malformed reference.
    #[error("cannot read the reference at position {0}")]
    Syntax(usize),
}

/// Spreadsheet column number (1-based) to letters.
#[must_use]
pub fn column_letters(mut n: i32) -> String {
    let mut out = Vec::new();
    while n > 0 {
        let r = (n - 1) % 26;
        out.push(b'A' + r as u8);
        n = (n - 1) / 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// `'Sheet name'` with quotes doubled.
#[must_use]
pub fn quote_sheet(sheet: &str) -> String {
    format!("'{}'", sheet.replace('\'', "''"))
}

#[derive(Debug, Default)]
struct Spec {
    all: bool,
    data: bool,
    headers: bool,
    totals: bool,
    this_row: bool,
    columns: Option<(String, String)>,
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '\\'
}
fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.' || c == '\\'
}

struct Parser<'a> {
    chars: Vec<char>,
    pos: usize,
    ctx: CellContext<'a>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn skip_spaces(&mut self) {
        while self.peek() == Some(' ') {
            self.pos += 1;
        }
    }
    fn expect(&mut self, c: char) -> Result<(), RewriteError> {
        if self.peek() == Some(c) {
            self.pos += 1;
            Ok(())
        } else {
            Err(RewriteError::Syntax(self.pos))
        }
    }
    /// Reads a name up to an unescaped `]` (not consumed).
    fn name_until_bracket(&mut self) -> Result<String, RewriteError> {
        let mut s = String::new();
        loop {
            match self.peek() {
                None => return Err(RewriteError::Syntax(self.pos)),
                Some(']') => return Ok(s),
                Some('[') => return Err(RewriteError::Syntax(self.pos)),
                Some('\'') => {
                    let next = self.chars.get(self.pos + 1).copied();
                    match next {
                        Some(c @ ('[' | ']' | '#' | '\'')) => {
                            s.push(c);
                            self.pos += 2;
                        }
                        _ => {
                            s.push('\'');
                            self.pos += 1;
                        }
                    }
                }
                Some(c) => {
                    s.push(c);
                    self.pos += 1;
                }
            }
        }
    }
    /// One `[...]` item inside a list: a specifier or a column name.
    fn bracket_item(&mut self, spec: &mut Spec) -> Result<Option<String>, RewriteError> {
        self.expect('[')?;
        let start = self.pos;
        let text = self.name_until_bracket()?;
        self.expect(']')?;
        if self.chars.get(start) == Some(&'#') {
            set_specifier(spec, &text, start)?;
            Ok(None)
        } else {
            Ok(Some(text))
        }
    }
    /// Parses the bracketed part after the table name (at `[`).
    fn spec(&mut self) -> Result<Spec, RewriteError> {
        let mut spec = Spec::default();
        self.expect('[')?;
        self.skip_spaces();
        match self.peek() {
            Some(']') => {
                self.pos += 1;
                spec.data = true;
            }
            Some('[') => loop {
                self.skip_spaces();
                if let Some(col) = self.bracket_item(&mut spec)? {
                    let mut last = col.clone();
                    if self.peek() == Some(':') {
                        self.pos += 1;
                        let start = self.pos;
                        last = self
                            .bracket_item(&mut Spec::default())?
                            .ok_or(RewriteError::Syntax(start))?;
                    }
                    if spec.columns.is_some() {
                        return Err(RewriteError::Syntax(self.pos));
                    }
                    spec.columns = Some((col, last));
                }
                self.skip_spaces();
                match self.peek() {
                    Some(',') => self.pos += 1,
                    Some(']') => {
                        self.pos += 1;
                        break;
                    }
                    _ => return Err(RewriteError::Syntax(self.pos)),
                }
            },
            Some('@') => {
                self.pos += 1;
                spec.this_row = true;
                match self.peek() {
                    Some(']') => self.pos += 1,
                    Some('[') => {
                        let start = self.pos;
                        let col = self
                            .bracket_item(&mut Spec::default())?
                            .ok_or(RewriteError::Syntax(start))?;
                        spec.columns = Some((col.clone(), col));
                        self.expect(']')?;
                    }
                    _ => {
                        let col = self.name_until_bracket()?;
                        self.expect(']')?;
                        spec.columns = Some((col.clone(), col));
                    }
                }
            }
            Some('#') => {
                let start = self.pos;
                let text = self.name_until_bracket()?;
                self.expect(']')?;
                set_specifier(&mut spec, &text, start)?;
            }
            _ => {
                let col = self.name_until_bracket()?;
                self.expect(']')?;
                spec.columns = Some((col.clone(), col));
            }
        }
        Ok(spec)
    }
}

fn set_specifier(spec: &mut Spec, text: &str, pos: usize) -> Result<(), RewriteError> {
    match text.to_lowercase().as_str() {
        "#all" => spec.all = true,
        "#data" => spec.data = true,
        "#headers" => spec.headers = true,
        "#totals" => spec.totals = true,
        "#this row" => spec.this_row = true,
        _ => return Err(RewriteError::Syntax(pos)),
    }
    Ok(())
}

fn resolve(t: &TableGeometry, spec: &Spec, ctx: CellContext<'_>) -> Result<String, RewriteError> {
    let (r1, r2) = if spec.this_row {
        if ctx.sheet != t.sheet || !(t.first_data_row()..=t.last_data_row()).contains(&ctx.row) {
            return Err(RewriteError::ThisRowOutside(t.name.clone()));
        }
        (ctx.row, ctx.row)
    } else if spec.all {
        (t.header_row, t.totals_row().unwrap_or(t.last_data_row()))
    } else {
        let mut lo = None::<i32>;
        let mut hi = None::<i32>;
        let mut take = |a: i32, b: i32| {
            lo = Some(lo.map_or(a, |x| x.min(a)));
            hi = Some(hi.map_or(b, |x| x.max(b)));
        };
        if spec.headers {
            take(t.header_row, t.header_row);
        }
        if spec.data || (!spec.headers && !spec.totals) {
            take(t.first_data_row(), t.last_data_row());
        }
        if spec.totals {
            let tr = t
                .totals_row()
                .ok_or_else(|| RewriteError::NoTotals(t.name.clone()))?;
            take(tr, tr);
        }
        match (lo, hi) {
            (Some(a), Some(b)) => (a, b),
            _ => (t.first_data_row(), t.last_data_row()),
        }
    };
    let (c1, c2) = match &spec.columns {
        None => (t.left_col, t.left_col + t.columns.len() as i32 - 1),
        Some((a, b)) => {
            let unknown = |c: &str| RewriteError::UnknownColumn {
                table: t.name.clone(),
                column: c.to_owned(),
            };
            let x = t.column_index(a).ok_or_else(|| unknown(a))?;
            let y = t.column_index(b).ok_or_else(|| unknown(b))?;
            (x.min(y), x.max(y))
        }
    };
    let mut out = quote_sheet(&t.sheet);
    let _ = write!(out, "!${}${}", column_letters(c1), r1);
    if (c1, r1) != (c2, r2) {
        let _ = write!(out, ":${}${}", column_letters(c2), r2);
    }
    Ok(out)
}

/// The setting that `spec` names in `Settings[...]`.
fn setting_of(spec: &Spec, pos: usize) -> Result<&str, RewriteError> {
    let whole = !(spec.all || spec.headers || spec.totals || spec.this_row);
    match &spec.columns {
        Some((name, last)) if whole && name == last => Ok(name.trim()),
        _ => Err(RewriteError::Syntax(pos)),
    }
}

/// The name in a reference that is one document setting (`Settings[Period]`)
/// and nothing else.
#[must_use]
pub fn setting_name(reference: &str) -> Option<String> {
    let reference = reference.trim();
    let bracket = reference.find('[')?;
    if !is_settings(&reference[..bracket]) {
        return None;
    }
    let mut p = Parser {
        chars: reference[bracket..].chars().collect(),
        pos: 0,
        ctx: CellContext {
            sheet: "",
            row: 0,
            col: 0,
        },
    };
    let spec = p.spec().ok()?;
    let name = setting_of(&spec, 0).ok()?.to_owned();
    p.peek().is_none().then_some(name)
}

/// Rewrites every structured reference in `formula` (with or without the
/// leading `=`) to A1 bounds, and those to a document setting to its value.
pub fn rewrite<'t>(
    formula: &str,
    ctx: CellContext<'_>,
    lookup: impl Fn(&str) -> Option<&'t TableGeometry>,
    tables: impl Iterator<Item = &'t TableGeometry>,
    settings: &SettingValues,
) -> Result<String, RewriteError> {
    let enclosing: Option<&TableGeometry> = tables
        .into_iter()
        .find(|t| t.contains_data_cell(ctx.sheet, ctx.row, ctx.col));
    let mut p = Parser {
        chars: formula.chars().collect(),
        pos: 0,
        ctx,
    };
    let mut out = String::with_capacity(formula.len() + 16);
    while let Some(c) = p.peek() {
        match c {
            '"' => {
                out.push(c);
                p.pos += 1;
                loop {
                    match p.peek() {
                        None => return Err(RewriteError::Syntax(p.pos)),
                        Some('"') if p.chars.get(p.pos + 1) == Some(&'"') => {
                            out.push_str("\"\"");
                            p.pos += 2;
                        }
                        Some('"') => {
                            out.push('"');
                            p.pos += 1;
                            break;
                        }
                        Some(ch) => {
                            out.push(ch);
                            p.pos += 1;
                        }
                    }
                }
            }
            '\'' => {
                out.push(c);
                p.pos += 1;
                loop {
                    match p.peek() {
                        None => return Err(RewriteError::Syntax(p.pos)),
                        Some('\'') if p.chars.get(p.pos + 1) == Some(&'\'') => {
                            out.push_str("''");
                            p.pos += 2;
                        }
                        Some('\'') => {
                            out.push('\'');
                            p.pos += 1;
                            break;
                        }
                        Some(ch) => {
                            out.push(ch);
                            p.pos += 1;
                        }
                    }
                }
            }
            '[' => {
                let t = enclosing.ok_or(RewriteError::Syntax(p.pos))?;
                let spec = p.spec()?;
                out.push_str(&resolve(t, &spec, p.ctx)?);
            }
            c if is_ident_start(c) => {
                let start = p.pos;
                while p.peek().is_some_and(is_ident_char) {
                    p.pos += 1;
                }
                let ident: String = p.chars[start..p.pos].iter().collect();
                if p.peek() == Some('[') {
                    let spec = p.spec()?;
                    if let Some(t) = lookup(&ident) {
                        out.push_str(&resolve(t, &spec, p.ctx)?);
                    } else if is_settings(&ident) {
                        let name = setting_of(&spec, start)?;
                        let value = settings
                            .literal(name)
                            .ok_or_else(|| RewriteError::UnknownSetting(name.to_owned()))?;
                        out.push_str(value);
                    } else {
                        return Err(RewriteError::UnknownTable(ident));
                    }
                } else {
                    out.push_str(&ident);
                }
            }
            _ => {
                out.push(c);
                p.pos += 1;
            }
        }
    }
    Ok(out)
}

/// Every name followed by `(` outside text and quoted sheet names, in order
/// of first use (upper case).
#[must_use]
pub fn function_names(formula: &str) -> Vec<String> {
    let chars: Vec<char> = formula.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' || c == '\'' {
            i += 1;
            while i < chars.len() {
                if chars[i] == c {
                    if chars.get(i + 1) == Some(&c) {
                        i += 2;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            i += 1;
        } else if c == '[' {
            // Skip a bracketed structured-reference part.
            let mut depth = 0;
            while i < chars.len() {
                match chars[i] {
                    '\'' => i += 1,
                    '[' => depth += 1,
                    ']' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            i += 1;
        } else if is_ident_start(c) {
            let start = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            if chars.get(i) == Some(&'(') {
                let name: String = chars[start..i].iter().collect::<String>().to_uppercase();
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

/// A name to change everywhere it is used (see [`rename_refs`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rename<'a> {
    /// A table: `Old[...]` becomes `New[...]`.
    Table {
        /// Current name.
        old: &'a str,
        /// New name.
        new: &'a str,
    },
    /// A named cell or range: `Old` (not followed by `[`, `(` or `!`).
    Name {
        /// Current name.
        old: &'a str,
        /// New name.
        new: &'a str,
    },
    /// A sheet: `Old!A1` or `'Old name'!A1`.
    Sheet {
        /// Current name.
        old: &'a str,
        /// New name.
        new: &'a str,
    },
}

/// Whether a sheet name can stand in a formula without quotes.
fn bare_sheet_ok(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let upper = name.to_uppercase();
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
        && !crate::looks_like_cell(&upper)
        && !crate::looks_like_r1c1(&upper)
}

/// A sheet name as it is written before `!`.
#[must_use]
pub fn sheet_prefix(name: &str) -> String {
    if bare_sheet_ok(name) {
        name.to_owned()
    } else {
        quote_sheet(name)
    }
}

/// Renames a table, named cell or sheet in a formula or Data Pill
/// reference. Text in double quotes and the inside of `[...]` are copied
/// untouched; names compare without regard to case.
#[must_use]
pub fn rename_refs(formula: &str, rename: Rename<'_>) -> String {
    let chars: Vec<char> = formula.chars().collect();
    let mut out = String::with_capacity(formula.len() + 8);
    let mut i = 0;
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    while i < chars.len() {
        let c = chars[i];
        if c == '"' || c == '\'' {
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == c {
                    if chars.get(i + 1) == Some(&c) {
                        i += 2;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            let end = (i + 1).min(chars.len());
            let quoted: String = chars[start..end].iter().collect();
            i = end;
            if let (Rename::Sheet { old, new }, '\'') = (rename, c)
                && chars.get(i) == Some(&'!')
            {
                let inner = quoted
                    .get(1..quoted.len().saturating_sub(1))
                    .unwrap_or_default()
                    .replace("''", "'");
                if same(&inner, old) {
                    out.push_str(&sheet_prefix(new));
                    continue;
                }
            }
            out.push_str(&quoted);
        } else if c == '[' {
            let start = i;
            let mut depth = 0;
            while i < chars.len() {
                match chars[i] {
                    '\'' => i += 1,
                    '[' => depth += 1,
                    ']' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            let end = (i + 1).min(chars.len());
            out.extend(&chars[start..end]);
            i = end;
        } else if is_ident_start(c) && (i == 0 || !is_ident_char(chars[i - 1])) {
            let start = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            let next = chars.get(i).copied();
            let replaced = match rename {
                Rename::Table { old, new } if next == Some('[') && same(&ident, old) => {
                    Some(new.to_owned())
                }
                Rename::Name { old, new }
                    if !matches!(next, Some('[' | '(' | '!')) && same(&ident, old) =>
                {
                    Some(new.to_owned())
                }
                Rename::Sheet { old, new } if next == Some('!') && same(&ident, old) => {
                    Some(sheet_prefix(new))
                }
                _ => None,
            };
            out.push_str(replaced.as_deref().unwrap_or(&ident));
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Tables named in a formula (`Name[...]`), lower case, in order of first use.
#[must_use]
pub fn table_names(formula: &str) -> Vec<String> {
    let mut found = Vec::new();
    let chars: Vec<char> = formula.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' || c == '\'' {
            i += 1;
            while i < chars.len() {
                if chars[i] == c {
                    if chars.get(i + 1) == Some(&c) {
                        i += 2;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            i += 1;
        } else if c == '[' {
            let mut depth = 0;
            while i < chars.len() {
                match chars[i] {
                    '\'' => i += 1,
                    '[' => depth += 1,
                    ']' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            i += 1;
        } else if is_ident_start(c) && (i == 0 || !is_ident_char(chars[i - 1])) {
            let start = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            if chars.get(i) == Some(&'[') {
                let name = chars[start..i].iter().collect::<String>().to_lowercase();
                if !found.contains(&name) {
                    found.push(name);
                }
            }
        } else {
            i += 1;
        }
    }
    found
}

/// Whether a formula or reference uses the named cell or range `name`.
#[must_use]
pub fn uses_name(formula: &str, name: &str) -> bool {
    rename_refs(
        formula,
        Rename::Name {
            old: name,
            new: "\u{1}",
        },
    ) != formula
}

/// Whether a formula or reference points at the sheet `sheet`.
#[must_use]
pub fn uses_sheet(formula: &str, sheet: &str) -> bool {
    rename_refs(
        formula,
        Rename::Sheet {
            old: sheet,
            new: "\u{1}",
        },
    ) != formula
}

/// A name a formula or reference uses, for [`used_names`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsedName {
    /// `Name[...]`, with the columns named inside the brackets (empty when
    /// they could not be read).
    Table {
        /// The table's name as written.
        name: String,
        /// Column names inside the brackets, as written.
        columns: Vec<String>,
    },
    /// `Name!` or `'Name'!`.
    Sheet(String),
    /// A word that is no function, cell, sheet or table: a named cell.
    Name(String),
}

/// Every table (with its columns), sheet and named cell that a formula or
/// Data Pill reference names, in order (gap fix 3, 2026-12-30). Text in
/// double quotes is skipped. Inside `LET` or `LAMBDA` words are not taken
/// as named cells, as they may be the formula's own.
#[must_use]
pub fn used_names(formula: &str) -> Vec<UsedName> {
    let chars: Vec<char> = formula.chars().collect();
    let upper = formula.to_uppercase();
    let own_words = upper.contains("LET(") || upper.contains("LAMBDA(");
    let mut out = Vec::new();
    let mut i = 0;
    let mut after_sheet = false;
    while i < chars.len() {
        let c = chars[i];
        let was_after_sheet = std::mem::take(&mut after_sheet);
        if c == '"' || c == '\'' {
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == c {
                    if chars.get(i + 1) == Some(&c) {
                        i += 2;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            let end = i.min(chars.len());
            i = (i + 1).min(chars.len());
            if c == '\'' && chars.get(i) == Some(&'!') {
                let inner: String = chars[start + 1..end].iter().collect();
                out.push(UsedName::Sheet(inner.replace("''", "'")));
                i += 1;
                after_sheet = true;
            }
        } else if c == '[' {
            i = bracket_close(&chars, i);
        } else if is_ident_start(c) && (i == 0 || !is_ident_char(chars[i - 1])) {
            let start = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            match chars.get(i) {
                Some('[') => {
                    let end = bracket_close(&chars, i);
                    let inside: String = chars[i..end].iter().collect();
                    let columns = bracket_columns(&inside);
                    out.push(UsedName::Table {
                        name: ident,
                        columns,
                    });
                    i = end;
                }
                Some('!') => {
                    out.push(UsedName::Sheet(ident));
                    i += 1;
                    after_sheet = true;
                }
                Some('(') => {}
                next => {
                    let up = ident.to_uppercase();
                    let before = start.checked_sub(1).and_then(|p| chars.get(p));
                    let in_range =
                        next == Some(&':') || before == Some(&':') || before == Some(&'$');
                    let cell_like = crate::looks_like_cell(&up)
                        || crate::looks_like_r1c1(&up)
                        || up == "TRUE"
                        || up == "FALSE"
                        || (in_range
                            && up.chars().all(|c| c.is_ascii_uppercase())
                            && up.len() <= 3)
                        || chars.get(i) == Some(&'$');
                    if !was_after_sheet && !own_words && !cell_like {
                        out.push(UsedName::Name(ident));
                    }
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

/// One past the `]` that closes the `[` at `i`.
fn bracket_close(chars: &[char], i: usize) -> usize {
    let mut depth = 0;
    let mut j = i;
    while j < chars.len() {
        match chars[j] {
            '\'' => j += 1,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return j + 1;
                }
            }
            _ => {}
        }
        j += 1;
    }
    chars.len()
}

/// The column names inside `[...]` (both ends of `[[A]:[B]]`).
fn bracket_columns(inside: &str) -> Vec<String> {
    let mut p = Parser {
        chars: inside.chars().collect(),
        pos: 0,
        ctx: CellContext {
            sheet: "",
            row: 0,
            col: 0,
        },
    };
    match p.spec() {
        Ok(Spec {
            columns: Some((first, last)),
            ..
        }) => {
            let mut v = vec![first.trim().to_owned()];
            if !last.trim().eq_ignore_ascii_case(first.trim()) {
                v.push(last.trim().to_owned());
            }
            v
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn loans() -> TableGeometry {
        TableGeometry {
            name: "Loans".into(),
            sheet: "Data".into(),
            header_row: 1,
            left_col: 2,
            columns: vec![
                "Branch".into(),
                "Principal".into(),
                "Rate [%]".into(),
                "NPL".into(),
            ],
            rows: 500,
            totals: true,
            source: None,
        }
    }

    fn rw(f: &str, sheet: &str, row: i32, col: i32) -> Result<String, RewriteError> {
        let t = loans();
        let ctx = CellContext { sheet, row, col };
        rewrite(
            f,
            ctx,
            |n: &str| (n.eq_ignore_ascii_case("loans")).then_some(&t),
            std::iter::once(&t),
            &SettingValues::default(),
        )
    }

    #[test]
    fn columns_and_specifiers() {
        let s = "Summary";
        assert_eq!(
            rw("=SUM(Loans[Principal])", s, 1, 1).unwrap(),
            "=SUM('Data'!$C$2:$C$501)"
        );
        assert_eq!(
            rw("=SUM(loans[[principal]])", s, 1, 1).unwrap(),
            "=SUM('Data'!$C$2:$C$501)"
        );
        assert_eq!(
            rw("=ROWS(Loans[])", s, 1, 1).unwrap(),
            "=ROWS('Data'!$B$2:$E$501)"
        );
        assert_eq!(
            rw("=ROWS(Loans[#Data])", s, 1, 1).unwrap(),
            "=ROWS('Data'!$B$2:$E$501)"
        );
        assert_eq!(
            rw("=ROWS(Loans[#All])", s, 1, 1).unwrap(),
            "=ROWS('Data'!$B$1:$E$502)"
        );
        assert_eq!(
            rw("=Loans[[#Headers],[NPL]]", s, 1, 1).unwrap(),
            "='Data'!$E$1"
        );
        assert_eq!(
            rw("=Loans[[#Totals],[Principal]]", s, 1, 1).unwrap(),
            "='Data'!$C$502"
        );
        assert_eq!(
            rw("=SUM(Loans[[#Headers],[#Data],[Principal]:[NPL]])", s, 1, 1).unwrap(),
            "=SUM('Data'!$C$1:$E$501)"
        );
        assert_eq!(
            rw("=AVERAGE(Loans[[Principal]:[Rate '[%']]])", s, 1, 1).unwrap(),
            "=AVERAGE('Data'!$C$2:$D$501)"
        );
    }

    #[test]
    fn this_row() {
        // Inside the table (row 10, a calculated column F next to it is not
        // inside, so use a cell in column E).
        assert_eq!(
            rw("=[@Principal]*2", "Data", 10, 5).unwrap(),
            "='Data'!$C$10*2"
        );
        assert_eq!(
            rw("=Loans[@[Rate '[%']]]", "Data", 10, 5).unwrap(),
            "='Data'!$D$10"
        );
        assert_eq!(
            rw("=Loans[[#This Row],[NPL]]", "Data", 10, 5).unwrap(),
            "='Data'!$E$10"
        );
        assert_eq!(
            rw("=[@Principal]", "Summary", 10, 5),
            Err(RewriteError::Syntax(1))
        );
        assert_eq!(
            rw("=Loans[@Principal]", "Summary", 10, 5),
            Err(RewriteError::ThisRowOutside("Loans".into()))
        );
    }

    #[test]
    fn text_and_sheet_names_are_left_alone() {
        assert_eq!(
            rw(r#"=IF(A1="Loans[Principal]","x",'Loans[x]'!A1)"#, "S", 1, 1).unwrap(),
            r#"=IF(A1="Loans[Principal]","x",'Loans[x]'!A1)"#
        );
        assert_eq!(rw("=A1+Sheet2!B2", "S", 1, 1).unwrap(), "=A1+Sheet2!B2");
    }

    #[test]
    fn errors() {
        assert_eq!(
            rw("=Nope[x]", "S", 1, 1),
            Err(RewriteError::UnknownTable("Nope".into()))
        );
        assert!(matches!(
            rw("=Loans[Interest]", "S", 1, 1),
            Err(RewriteError::UnknownColumn { .. })
        ));
        assert!(matches!(
            rw("=Loans[#Bogus]", "S", 1, 1),
            Err(RewriteError::Syntax(_))
        ));
        assert!(matches!(
            rw("=Loans[Principal", "S", 1, 1),
            Err(RewriteError::Syntax(_))
        ));
        assert!(matches!(
            rw("=\"open", "S", 1, 1),
            Err(RewriteError::Syntax(_))
        ));
    }

    #[test]
    fn letters_and_functions() {
        assert_eq!(column_letters(1), "A");
        assert_eq!(column_letters(26), "Z");
        assert_eq!(column_letters(27), "AA");
        assert_eq!(column_letters(16_384), "XFD");
        assert_eq!(
            function_names(r#"=sum(Loans[Principal])+XLOOKUP("a(",B:B,C:C)+'x('!A1"#),
            vec!["SUM", "XLOOKUP"]
        );
    }

    #[test]
    fn renames_tables_names_and_sheets() {
        let f = "=SUM(Loans[Principal])+loans[[#Totals],[NPL]]+LoansX[A]+\"Loans[x]\"";
        assert_eq!(
            rename_refs(
                f,
                Rename::Table {
                    old: "Loans",
                    new: "Credit"
                }
            ),
            "=SUM(Credit[Principal])+Credit[[#Totals],[NPL]]+LoansX[A]+\"Loans[x]\""
        );
        let f = "=Rate*2+RATE(1,2,3)+Rate[x]+Sheet1!Rate+Rates";
        assert_eq!(
            rename_refs(
                f,
                Rename::Name {
                    old: "rate",
                    new: "CAR"
                }
            ),
            "=CAR*2+RATE(1,2,3)+Rate[x]+Sheet1!CAR+Rates"
        );
        let f = "=Data!A1+'Data'!B2+'My Data'!C3+DataX!A1+Data";
        assert_eq!(
            rename_refs(
                f,
                Rename::Sheet {
                    old: "data",
                    new: "Loan book"
                }
            ),
            "='Loan book'!A1+'Loan book'!B2+'My Data'!C3+DataX!A1+Data"
        );
        assert_eq!(
            rename_refs(
                "='My Data'!C3",
                Rename::Sheet {
                    old: "My Data",
                    new: "Summary"
                }
            ),
            "=Summary!C3"
        );
        assert_eq!(
            rename_refs(
                "=x!A1",
                Rename::Sheet {
                    old: "x",
                    new: "A1"
                }
            ),
            "='A1'!A1"
        );
        assert_eq!(
            table_names("=Loans[A]+x+capital[[#All]]+\"T[1]\""),
            ["loans", "capital"]
        );
        assert!(uses_name("=CAR*2", "car"));
        assert!(!uses_name("=CAR(1)", "car"));
        assert!(uses_sheet("='Sheet 1'!A1", "sheet 1"));
    }
}
