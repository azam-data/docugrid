//! Moves the A1 references in a formula, as a spreadsheet does when a
//! formula is copied to another cell (Phase 11-1, the Calc copy fix).
//!
//! Only plain A1 references move: `B2`, `$B2`, `B$2`, `B2:C9`, whole
//! columns `B:C` and whole rows `2:9`, with or without a sheet in front.
//! A `$` keeps its part fixed. Text in double quotes, quoted sheet names,
//! structured references (`Loans[Principal]`, `[@Col]`), function names and
//! named cells are copied untouched. A reference moved off the sheet becomes
//! `#REF!`, as Excel does.

use crate::structref::column_letters;
use crate::{MAX_COLUMN, MAX_ROW};

/// One end of an A1 reference. A whole-column end has no row, a whole-row
/// end no column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefEnd {
    /// Row (1-based), or `None` for a whole column.
    pub row: Option<i32>,
    /// Column (1-based), or `None` for a whole row.
    pub col: Option<i32>,
    /// `$` before the row.
    pub row_fixed: bool,
    /// `$` before the column.
    pub col_fixed: bool,
}

impl RefEnd {
    /// Moves the parts without a `$` by `rows` and `cols`; `None` when the
    /// result falls off the sheet.
    #[must_use]
    pub fn shifted(self, rows: i32, cols: i32) -> Option<Self> {
        let row = match self.row {
            Some(r) if !self.row_fixed => Some(on_sheet(r.checked_add(rows)?, MAX_ROW)?),
            r => r,
        };
        let col = match self.col {
            Some(c) if !self.col_fixed => Some(on_sheet(c.checked_add(cols)?, MAX_COLUMN)?),
            c => c,
        };
        Some(Self { row, col, ..self })
    }

    fn write(self, out: &mut String) {
        if let Some(c) = self.col {
            if self.col_fixed {
                out.push('$');
            }
            out.push_str(&column_letters(c));
        }
        if let Some(r) = self.row {
            if self.row_fixed {
                out.push('$');
            }
            out.push_str(&r.to_string());
        }
    }
}

fn on_sheet(n: i32, max: i32) -> Option<i32> {
    (1..=max).contains(&n).then_some(n)
}

/// Rewrites every A1 reference end through `map`. When `map` gives `None`
/// for either end, the whole reference (and its sheet name) becomes `#REF!`.
#[must_use]
pub fn move_refs(formula: &str, mut map: impl FnMut(RefEnd) -> Option<RefEnd>) -> String {
    let chars: Vec<char> = formula.chars().collect();
    let mut out = String::with_capacity(formula.len() + 8);
    let mut i = 0;
    // Where the last name or quoted text began in `out`, and, once a `!`
    // follows it, where the sheet prefix of the next reference began.
    let mut last_name: Option<usize> = None;
    let mut prefix: Option<usize> = None;
    while i < chars.len() {
        let c = chars[i];
        let start = out.len();
        let after_name = last_name.take();
        let sheet_at = prefix.take();
        if c == '"' || c == '\'' {
            let end = quoted_end(&chars, i);
            out.extend(&chars[i..end]);
            i = end;
            last_name = (c == '\'').then_some(start);
        } else if c == '[' {
            let end = bracket_end(&chars, i);
            out.extend(&chars[i..end]);
            i = end;
        } else if c == '!' {
            out.push(c);
            i += 1;
            prefix = after_name;
        } else if starts_token(&chars, i) {
            if let Some((a, b, end)) = reference(&chars, i) {
                let moved = map(a).and_then(|a| match b {
                    Some(b) => map(b).map(|b| (a, Some(b))),
                    None => Some((a, None)),
                });
                match moved {
                    Some((a, b)) => {
                        a.write(&mut out);
                        if let Some(b) = b {
                            out.push(':');
                            b.write(&mut out);
                        }
                    }
                    None => {
                        out.truncate(sheet_at.unwrap_or(out.len()));
                        out.push_str("#REF!");
                    }
                }
                i = end;
            } else {
                // A name, function, number or the like: copied whole, so no
                // reference is found inside it.
                let end = word_end(&chars, i);
                out.extend(&chars[i..end]);
                last_name = chars[i].is_alphabetic().then_some(start);
                i = end;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | '\\' | '$')
}

fn starts_token(chars: &[char], i: usize) -> bool {
    let c = chars[i];
    (c.is_alphanumeric() || c == '$' || c == '_' || c == '\\')
        && (i == 0 || !is_word_char(chars[i - 1]))
}

fn word_end(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && is_word_char(chars[i]) {
        i += 1;
    }
    i
}

fn quoted_end(chars: &[char], i: usize) -> usize {
    let q = chars[i];
    let mut j = i + 1;
    while j < chars.len() {
        if chars[j] == q {
            if chars.get(j + 1) == Some(&q) {
                j += 2;
                continue;
            }
            return j + 1;
        }
        j += 1;
    }
    chars.len()
}

fn bracket_end(chars: &[char], i: usize) -> usize {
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

/// One reference end at `i`: `$?LETTERS$?DIGITS`, `$?LETTERS` or `$?DIGITS`.
fn end_at(chars: &[char], mut i: usize) -> Option<(RefEnd, usize)> {
    let col_fixed = chars.get(i) == Some(&'$');
    if col_fixed {
        i += 1;
    }
    let letters_start = i;
    let mut col = 0i32;
    while let Some(c) = chars.get(i).filter(|c| c.is_ascii_alphabetic()) {
        if i - letters_start == 3 {
            return None;
        }
        col = col * 26 + i32::from(c.to_ascii_uppercase() as u8 - b'A') + 1;
        i += 1;
    }
    let has_col = i > letters_start;
    if has_col && col > MAX_COLUMN {
        return None;
    }
    let row_fixed = chars.get(i) == Some(&'$');
    if row_fixed {
        i += 1;
    }
    let digits_start = i;
    let mut row = 0i64;
    while let Some(d) = chars.get(i).and_then(|c| c.to_digit(10)) {
        row = row * 10 + i64::from(d);
        if row > i64::from(MAX_ROW) {
            return None;
        }
        i += 1;
    }
    let has_row = i > digits_start;
    if has_row && row == 0 {
        return None;
    }
    if !has_col && !has_row {
        return None;
    }
    // `$` before the row part only means something when a row follows.
    if row_fixed && !has_row {
        return None;
    }
    if col_fixed && !has_col {
        // `$5` is a fixed row: the `$` was the row's.
        return Some((
            RefEnd {
                row: Some(i32::try_from(row).ok()?),
                col: None,
                row_fixed: true,
                col_fixed: false,
            },
            i,
        ));
    }
    Some((
        RefEnd {
            row: has_row.then(|| i32::try_from(row).unwrap_or(MAX_ROW)),
            col: has_col.then_some(col),
            row_fixed,
            col_fixed,
        },
        i,
    ))
}

/// A whole A1 reference at `i`, with where it ends.
fn reference(chars: &[char], i: usize) -> Option<(RefEnd, Option<RefEnd>, usize)> {
    let (a, mut end) = end_at(chars, i)?;
    let mut b = None;
    if chars.get(end) == Some(&':')
        && let Some((second, e)) = end_at(chars, end + 1)
        && a.row.is_some() == second.row.is_some()
        && a.col.is_some() == second.col.is_some()
    {
        b = Some(second);
        end = e;
    }
    // A lone column or row is not a reference ("SUM", "2").
    if b.is_none() && (a.row.is_none() || a.col.is_none()) {
        return None;
    }
    // Followed by more of a word, a call, a table or a sheet mark: a name.
    if chars
        .get(end)
        .is_some_and(|&c| is_word_char(c) || matches!(c, '(' | '[' | '!'))
    {
        return None;
    }
    Some((a, b, end))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn by(formula: &str, rows: i32, cols: i32) -> String {
        move_refs(formula, |e| e.shifted(rows, cols))
    }

    #[test]
    fn relative_parts_move_and_fixed_parts_stay() {
        assert_eq!(by("=A1+$B1+C$1+$D$1", 2, 1), "=B3+$B3+D$1+$D$1");
        assert_eq!(by("=SUM(a1:b2)", 1, 0), "=SUM(A2:B3)");
        assert_eq!(by("=SUM(B:C)+SUM(2:3)", 1, 1), "=SUM(C:D)+SUM(3:4)");
        assert_eq!(by("=SUM($B:C)", 0, 1), "=SUM($B:D)");
    }

    #[test]
    fn sheets_quotes_tables_and_functions_are_left_alone() {
        assert_eq!(by("=Data!C3*2", 1, 0), "=Data!C4*2");
        assert_eq!(by("='My data'!C3", 1, 0), "='My data'!C4");
        assert_eq!(by("=Q1!A1", 1, 0), "=Q1!A2");
        assert_eq!(by("=\"A1\"&A1", 1, 0), "=\"A1\"&A2");
        assert_eq!(
            by("=SUM(Loans[Principal])+[@Rate]", 5, 5),
            "=SUM(Loans[Principal])+[@Rate]"
        );
        assert_eq!(
            by("=LOG10(A1)+ATAN2(B1,C1)", 1, 0),
            "=LOG10(A2)+ATAN2(B2,C2)"
        );
        assert_eq!(by("=rate_1*A1+abc1x", 1, 0), "=rate_1*A2+abc1x");
        assert_eq!(by("=1.5E3+A1+TRUE", 1, 0), "=1.5E3+A2+TRUE");
        assert_eq!(by("=IF(A1>2,\"x\",#N/A)", 1, 0), "=IF(A2>2,\"x\",#N/A)");
    }

    #[test]
    fn off_the_sheet_becomes_ref_error() {
        assert_eq!(by("=A1+B5", -1, 0), "=#REF!+B4");
        assert_eq!(by("=SUM(Data!A1:A3)", -1, 0), "=SUM(#REF!)");
        assert_eq!(by("=SUM('My data'!A1:A3)+1", 0, -1), "=SUM(#REF!)+1");
        assert_eq!(by("=$A$1", -5, -5), "=$A$1");
    }

    #[test]
    fn a_custom_map_sees_each_end() {
        // Transposing: row and column offsets swap.
        let out = move_refs("=A2+B1", |e| {
            Some(RefEnd {
                row: e.col,
                col: e.row,
                ..e
            })
        });
        assert_eq!(out, "=B1+A2");
    }
}
