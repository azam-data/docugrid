//! Mail merge (Phase MD): the open document once for each row of a Calc
//! table, as a file each, as one file, or on paper.
//!
//! A setting of the document that has the name of a column takes the row's
//! value ([`MergeTable::settings`]), so the live values, tables, charts and
//! views that read the setting show that row's numbers. The document itself
//! doesn't change: each copy is a snapshot like that of an export
//! ([`super::export_ops`]), and in one file the copies are what the documents
//! of a group are.

use std::path::{Path, PathBuf};

use dgd_vault::write_atomic;
use docugrid_ast::{Setting, SettingValue, date_parts};
use docugrid_calc::{CalcError, CalcValue};

use super::export_ops::{Bundle, Stopped, Target, all_notes};
use super::{RenderInput, Result, Session};
use crate::host::Host;
use crate::ipc::{GroupNumbers, MailMerge, MergeColumn, MergeRow, Response};
use crate::util::{file_name, file_name_part, scrub_paths};

/// Most copies one mail merge makes.
const MAX_COPIES: usize = 500;
/// Most rows with something wrong that are listed.
const MAX_PROBLEMS: usize = 20;

/// A cell as a setting takes it.
struct Cell {
    /// As Calc shows it.
    shown: String,
    value: CalcValue,
    /// `YYYY-MM-DD`, if it is a date.
    date: Option<String>,
}

/// A row that isn't empty.
struct Row {
    /// What names its file or bookmark.
    name: String,
    cells: Vec<Cell>,
}

/// The table of a mail merge as it is now.
struct MergeTable {
    columns: Vec<String>,
    rows: Vec<Row>,
}

impl MergeTable {
    /// The column that fills `setting`: the one of its name, or else the one
    /// whose name it is but for signs that a setting's name can't have.
    fn column_for(&self, setting: &Setting) -> Option<usize> {
        let find = |f: &dyn Fn(&String) -> bool| self.columns.iter().position(f);
        find(&|c| setting.is_called(c.trim()))
            .or_else(|| find(&|c| setting_name(c).is_some_and(|n| setting.is_called(&n))))
    }

    /// `own` settings with those that a column fills as `row` has them; or
    /// what is wrong with the row's cells.
    fn settings(&self, row: &Row, own: &[Setting]) -> std::result::Result<Vec<Setting>, String> {
        let filled = |s: &Setting| {
            let Some(column) = self.column_for(s) else {
                return Ok(s.clone());
            };
            let value = row.cells[column]
                .as_setting(&s.value)
                .map_err(|why| format!("{}: {} {why}", row.name, self.columns[column]))?;
            Ok(Setting {
                name: s.name.clone(),
                value,
            })
        };
        own.iter().map(filled).collect()
    }

    /// The columns, with the settings they fill or could.
    fn described(&self, own: &[Setting]) -> Vec<MergeColumn> {
        let names: Vec<Option<String>> = self.columns.iter().map(|c| setting_name(c)).collect();
        let same = |a: &Option<String>, b: &Option<String>| match (a, b) {
            (Some(a), Some(b)) => a.to_lowercase() == b.to_lowercase(),
            _ => false,
        };
        let one = |(at, name): (usize, &String)| MergeColumn {
            name: name.clone(),
            fills: own
                .iter()
                .find(|s| self.column_for(s) == Some(at))
                .map(|s| s.name.clone()),
            setting: names[at]
                .clone()
                .filter(|_| !names[..at].iter().any(|n| same(n, &names[at])))
                .and_then(|name| {
                    let value = self.first_value(at)?;
                    Some(Setting { name, value })
                }),
        };
        self.columns.iter().enumerate().map(one).collect()
    }

    /// The first row's value of a column, in the kind that suits all of it:
    /// a date, a number that is shown as it is, else the text that Calc
    /// shows, with the cell's own number format.
    fn first_value(&self, column: usize) -> Option<SettingValue> {
        let cells = || self.rows.iter().map(|r| &r.cells[column]);
        let plain = |c: &Cell| matches!(c.value, CalcValue::Number(n) if n.to_string() == c.shown);
        let kind = if cells().all(|c| c.date.is_some()) {
            SettingValue::Date(String::new())
        } else if cells().all(plain) {
            SettingValue::Number(0.0)
        } else {
            SettingValue::Text(String::new())
        };
        cells().next()?.as_setting(&kind).ok()
    }
}

impl Cell {
    /// The value for a setting that holds what `kind` does, or why there is
    /// none.
    fn as_setting(&self, kind: &SettingValue) -> std::result::Result<SettingValue, String> {
        if let CalcValue::Error(e) = &self.value {
            return Err(format!("shows {e}"));
        }
        let wrong = |what: &str| match self.shown.is_empty() {
            true => format!("is empty, and its setting holds {what}"),
            false => format!("is not {what}, as its setting is"),
        };
        match kind {
            SettingValue::Text(_) if self.shown.chars().count() > Setting::MAX_TEXT_CHARS => Err(
                format!("has more than {} characters", Setting::MAX_TEXT_CHARS),
            ),
            SettingValue::Text(_) => Ok(SettingValue::Text(self.shown.clone())),
            SettingValue::Number(_) => match self.value {
                CalcValue::Number(n) => Ok(SettingValue::Number(n)),
                _ => Err(wrong("a number")),
            },
            SettingValue::Date(_) => match &self.date {
                Some(date) => Ok(SettingValue::Date(date.clone())),
                None => Err(wrong("a date")),
            },
        }
    }
}

/// A column's name as a setting can have it: `Balance (Tk)` is `Balance Tk`.
fn setting_name(column: &str) -> Option<String> {
    let kept = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.');
    let words = column.replace(|c| !kept(c), " ");
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = words.chars().take(Setting::MAX_NAME_CHARS).collect();
    let name = name.trim_end().to_owned();
    (!name.is_empty()).then_some(name)
}

/// Whether a number format shows a date: it has a day or a year outside
/// quoted text and `[...]`.
fn shows_date(format: &str) -> bool {
    let mut until = None;
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        match (until, c) {
            (Some(end), _) if c == end => until = None,
            (Some(_), _) => {}
            (None, '"') => until = Some('"'),
            (None, '[') => until = Some(']'),
            (None, '\\') => {
                chars.next();
            }
            (None, 'd' | 'D' | 'y' | 'Y') => return true,
            _ => {}
        }
    }
    false
}

/// The day that Calc counts as `serial`, as `YYYY-MM-DD`.
fn date_of(serial: f64) -> Option<String> {
    let first = chrono::NaiveDate::from_ymd_opt(1899, 12, 30)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let days = (0.0..3_000_000.0)
        .contains(&serial)
        .then(|| chrono::Days::new(serial as u64))?;
    let date = first.checked_add_days(days)?.to_string();
    date_parts(&date).map(|_| date)
}

/// The files of the rows go beside the one the user named, called after it
/// and the row. No file that is there already is written over.
fn row_file(asked: &Path, row: &str) -> PathBuf {
    let part = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, end) = (part(asked.file_stem()), part(asked.extension()));
    let name = format!("{stem} - {}", file_name_part(row));
    let mut file = asked.with_file_name(format!("{name}.{end}"));
    let mut n = 2;
    while file.exists() {
        file.set_file_name(format!("{name} ({n}).{end}"));
        n += 1;
    }
    file
}

/// Writes a file for each copy in `bundle`, from what `make` makes of it.
pub(super) fn save_each(
    bundle: Bundle,
    asked: &Path,
    make: impl Fn(&Bundle) -> std::result::Result<(Vec<u8>, Vec<String>), String>,
) -> Response {
    let mut file_names = Vec::with_capacity(bundle.members.len());
    let mut warnings = Vec::new();
    for (name, input) in bundle.members {
        let copy = Bundle::alone(input);
        let saved = make(&copy).and_then(|(bytes, more)| {
            let file = row_file(asked, &name);
            write_atomic(&file, &bytes)
                .map_err(|e| scrub_paths(&format!("could not write it: {e}"), [file.as_path()]))?;
            warnings.extend(more);
            Ok(file_name(&file))
        });
        match saved {
            Ok(file) => file_names.push(file),
            Err(why) => {
                let before = match file_names.len() {
                    0 => "No file was saved.".to_owned(),
                    n => format!("Files saved before it: {n}."),
                };
                return Response::error(format!("{name}: {why}. {before}"));
            }
        }
    }
    Response::ExportedFiles {
        file_names,
        warnings: all_notes(warnings, bundle.notes),
    }
}

impl<H: Host> Session<H> {
    pub(super) fn mail_merge_table(
        &mut self,
        table: &str,
        name_by: Option<&str>,
    ) -> Result<Response> {
        self.settle_settings();
        let table = self.merge_table(table, name_by)?;
        Ok(Response::MailMergeTable {
            columns: table.described(&self.doc.document().settings),
            rows: table.rows.into_iter().map(|r| r.name).collect(),
        })
    }

    /// Reads the Calc table `name`, whose rows the column `name_by` names.
    fn merge_table(&self, name: &str, name_by: Option<&str>) -> Result<MergeTable> {
        let calc = &self.doc.calc;
        let t = calc
            .table(name)
            .ok_or_else(|| format!("There is no table named {name} in Calc."))?;
        let named = match name_by {
            None => 0,
            Some(by) => {
                let wanted = by.to_lowercase();
                let at = t.columns.iter().position(|c| c.to_lowercase() == wanted);
                at.ok_or_else(|| super::calc_ops::no_column(&t.name, by, &t.columns))?
            }
        };
        let mut rows = Vec::new();
        for (n, row) in (1..).zip(t.header_row + 1..=t.header_row + t.rows) {
            let cell = |col| {
                let value = calc.value(&t.sheet, row, col)?;
                let shown = calc.formatted(&t.sheet, row, col)?;
                // A setting is one line.
                let shown = shown.split_whitespace().collect::<Vec<_>>().join(" ");
                let date = match value {
                    CalcValue::Number(n) => shows_date(&calc.number_format(&t.sheet, row, col))
                        .then(|| date_of(n))
                        .flatten(),
                    _ => date_parts(&shown).map(|_| shown.clone()),
                };
                Ok::<_, CalcError>(Cell { shown, value, date })
            };
            let cells = (t.left_col..)
                .take(t.columns.len())
                .map(cell)
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            if cells.iter().all(|c| c.shown.is_empty()) {
                continue;
            }
            if rows.len() == MAX_COPIES {
                return Err(format!(
                    "{} has more than {MAX_COPIES} rows, the most that a mail merge makes copies for. Filter it in a view and send that to Calc.",
                    t.name
                ));
            }
            let name = match cells[named].shown.as_str() {
                "" => format!("Row {n}"),
                shown => shown.to_owned(),
            };
            rows.push(Row { name, cells });
        }
        if rows.is_empty() {
            return Err(format!("{} has no rows yet.", t.name));
        }
        Ok(MergeTable {
            columns: t.columns.clone(),
            rows,
        })
    }

    /// Copies and checks what a mail merge needs.
    pub(super) fn merge_bundle(
        &mut self,
        target: Target,
        changes: bool,
        merge: &MailMerge,
    ) -> std::result::Result<Bundle, Stopped> {
        self.settle_settings();
        let table = self.merge_table(&merge.table, merge.name_by.as_deref())?;
        let own = self.doc.document().settings.clone();
        if !own.iter().any(|s| table.column_for(s).is_some()) {
            return Err(Stopped::Failed(format!(
                "No setting of this document has the name of a column of {}, so all the copies would be the same. Add the columns to its settings first.",
                merge.table
            )));
        }
        let mut settings = Vec::with_capacity(table.rows.len());
        let mut problems = Vec::new();
        for row in &table.rows {
            match table.settings(row, &own) {
                Ok(filled) => settings.push(filled),
                Err(why) => problems.push(why),
            }
        }
        if !problems.is_empty() {
            let more = problems.len().saturating_sub(MAX_PROBLEMS);
            problems.truncate(MAX_PROBLEMS);
            problems.extend((more > 0).then(|| format!("Rows like these: {more} more.")));
            return Err(Stopped::Problems(problems));
        }

        let mut notes = Vec::new();
        let mut members: Vec<(String, RenderInput)> = Vec::with_capacity(settings.len());
        // What is wrong with one copy is likely wrong with all: the first
        // that has something says it.
        self.with_settings(settings, |session, n, missing| {
            let name = &table.rows[n].name;
            let (mut input, note) = session.checked(target, changes, missing).map_err(|list| {
                Stopped::Problems(list.iter().map(|p| format!("{name}: {p}")).collect())
            })?;
            notes.extend(note.filter(|n| !notes.contains(n)));
            if let Some((_, first)) = members.first() {
                input.assets = first.assets.clone();
            }
            members.push((name.clone(), input));
            Ok::<_, Stopped>(())
        })?;
        Ok(Bundle {
            title: self.doc.document().title.clone(),
            front: None,
            members,
            group: Some(GroupNumbers::Restart),
            notes,
        })
    }

    /// The copy for one row, for the preview.
    pub(super) fn merge_copy(&mut self, which: &MergeRow, changes: bool) -> Result<RenderInput> {
        self.settle_settings();
        let table = self.merge_table(&which.table, None)?;
        let row = table
            .rows
            .get(which.row)
            .ok_or_else(|| format!("{} has no such row any more.", which.table))?;
        let settings = table.settings(row, &self.doc.document().settings)?;
        let mut copy = None;
        self.with_settings([settings], |session, _, _| {
            copy = Some(session.snapshot(true, changes));
            Ok::<_, String>(())
        })?;
        copy.ok_or_else(|| "The copy could not be made.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_format_with_a_day_or_a_year_is_a_date() {
        for date in ["dd-mmm-yyyy", "[$-409]d/m", "yyyy", "[Red]mmm yy;@"] {
            assert!(shows_date(date), "{date}");
        }
        for other in [
            "General",
            "#,##0.00",
            "[Red]0",
            "0 \"days\"",
            "h:mm",
            "0\\d",
        ] {
            assert!(!shows_date(other), "{other}");
        }
        assert_eq!(date_of(46_387.75).as_deref(), Some("2026-12-31"));
        assert_eq!(date_of(1.0), None, "before 1900");
        assert_eq!(date_of(-1.0), None);
        assert_eq!(date_of(f64::NAN), None);
    }

    #[test]
    fn a_columns_name_becomes_one_a_setting_can_have() {
        let named = |c: &str| setting_name(c).unwrap_or_default();
        assert_eq!(named("Balance (Tk)"), "Balance Tk");
        assert_eq!(named(" No. of a/cs "), "No. of a cs");
        assert_eq!(named("শাখা"), "শাখা");
        assert_eq!(named("%"), "");
        assert_eq!(named(&"a".repeat(80)).len(), Setting::MAX_NAME_CHARS);
    }

    #[test]
    fn files_are_named_after_the_row_and_none_is_written_over() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let asked = dir.path().join("Letter.pdf");
        let named = |row: &str| file_name(&row_file(&asked, row));
        assert_eq!(named("Cox's Bazar: A/B?"), "Letter - Cox's Bazar_ A_B_.pdf");
        std::fs::write(dir.path().join("Letter - Dhaka.pdf"), "x").unwrap_or_default();
        assert_eq!(named("Dhaka"), "Letter - Dhaka (2).pdf");
    }
}
