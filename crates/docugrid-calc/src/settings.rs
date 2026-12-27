//! The settings of the open document as formulas read them (Phase MD):
//! `=SUMIFS(Sales[Amount], Sales[Period], Settings[Period])`.
//!
//! They look like a table named `Settings` but are in no sheet. The rewriter
//! ([`crate::structref`]) puts a setting's value in the formula that IronCalc
//! calculates, so there are no cells to edit, undo or save, and another
//! document's settings are just another rewrite.

use std::collections::BTreeMap;

use docugrid_ast::{SETTINGS_TABLE, Setting, SettingValue, date_parts};

use crate::{CalcWorkbook, RewriteError, structref};

/// A setting as a formula holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    /// The value as written in a formula: `"Q4 2026"`, `4`, `DATE(2026,12,31)`.
    literal: String,
    /// The value as a live value shows it.
    shown: String,
}

/// The settings that formulas read now, by lower-case name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingValues(BTreeMap<String, Entry>);

impl SettingValues {
    /// `settings`, with dates shown as `show_date` writes them.
    #[must_use]
    pub fn new(settings: &[Setting], show_date: impl Fn(i32, u8, u8) -> String) -> Self {
        let entry = |s: &Setting| {
            let entry = match &s.value {
                SettingValue::Text(t) => Entry {
                    literal: format!("\"{}\"", t.replace('"', "\"\"")),
                    shown: t.clone(),
                },
                SettingValue::Number(n) => Entry {
                    literal: format!("({n})"),
                    shown: n.to_string(),
                },
                SettingValue::Date(d) => {
                    let (y, m, d) = date_parts(d)?;
                    Entry {
                        literal: format!("DATE({y},{m},{d})"),
                        shown: show_date(y, m, d),
                    }
                }
            };
            Some((s.name.to_lowercase(), entry))
        };
        Self(settings.iter().filter_map(entry).collect())
    }

    /// What `Settings[name]` stands for in a formula.
    pub(crate) fn literal(&self, name: &str) -> Option<&str> {
        self.0.get(&name.to_lowercase()).map(|e| e.literal.as_str())
    }
}

/// Whether `name` is the one that references to settings start with.
pub(crate) fn is_settings(name: &str) -> bool {
    name.eq_ignore_ascii_case(SETTINGS_TABLE)
}

impl CalcWorkbook {
    /// Has formulas read `settings` from now on; true when that changed one
    /// (then [`Self::evaluate`] is due).
    pub fn set_settings(&mut self, settings: SettingValues) -> bool {
        if self.settings == settings {
            return false;
        }
        self.settings = settings;
        self.rewrite_settings()
    }

    /// Whether a formula reads a setting.
    #[must_use]
    pub fn reads_settings(&self) -> bool {
        !self.has_settings_table() && self.formulas.values().any(|f| reads_setting(f))
    }

    /// The names that formulas read and no setting has.
    #[must_use]
    pub fn missing_settings(&self) -> Vec<String> {
        let missing = self.broken.values().filter_map(|why| match why {
            RewriteError::UnknownSetting(name) => Some(name.clone()),
            _ => None,
        });
        missing.collect()
    }

    /// Rewrites the formulas that read a setting; true if there are any.
    pub(crate) fn rewrite_settings(&mut self) -> bool {
        if self.has_settings_table() {
            return false;
        }
        let readers: Vec<_> = self
            .formulas
            .iter()
            .filter(|(_, f)| reads_setting(f))
            .map(|(at, _)| at.clone())
            .collect();
        for at in &readers {
            if let Ok(index) = self.sheet_index(&at.sheet) {
                // One that can't be calculated is listed in `broken`.
                let _ = self.apply_formula(at, index);
            }
        }
        !readers.is_empty()
    }

    /// A file from before document settings may have a table of that name; it
    /// goes first.
    pub(crate) fn has_settings_table(&self) -> bool {
        self.table(SETTINGS_TABLE).is_some()
    }

    /// The text of a live value that is one setting: `Some(None)` when the
    /// document has no such setting, `None` for any other reference.
    pub(crate) fn setting_shown(&self, reference: &str) -> Option<Option<String>> {
        if self.has_settings_table() {
            return None;
        }
        let name = structref::setting_name(reference)?;
        let entry = self.settings.0.get(&name.to_lowercase());
        Some(entry.map(|e| e.shown.clone()))
    }
}

fn reads_setting(formula: &str) -> bool {
    // Reading a formula's names takes longer than looking for a bracket.
    formula.contains('[')
        && structref::table_names(formula)
            .iter()
            .any(|t| is_settings(t))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::{CalcValue, CellInput};

    fn values(period: &str, days: f64) -> SettingValues {
        let one = |name: &str, value| Setting {
            name: name.into(),
            value,
        };
        SettingValues::new(
            &[
                one("Period", SettingValue::Text(period.into())),
                one("Days ahead", SettingValue::Number(days)),
                one("As at", SettingValue::Date("2026-12-31".into())),
            ],
            |y, m, d| format!("{d}/{m}/{y}"),
        )
    }

    fn book(formulas: &[&str]) -> CalcWorkbook {
        let mut b = CalcWorkbook::new();
        for (row, f) in (1..).zip(formulas) {
            b.set_cell("Sheet1", row, 1, CellInput::Formula((*f).into()))
                .unwrap();
        }
        b
    }

    #[test]
    fn formulas_read_the_settings_they_are_given() {
        let mut b = book(&[
            "=Settings[Period]&\"!\"",
            "=10-settings[days ahead]",
            "=YEAR(Settings[As at])",
            "=\"Settings[Period]\"",
        ]);
        assert!(b.reads_settings());
        assert_eq!(b.broken_formulas().len(), 3);
        for (period, days) in [("Say \"Q4\"", 30.0), ("Q3", -1.5)] {
            assert!(b.set_settings(values(period, days)));
            b.evaluate();
            let at = |row| b.value("Sheet1", row, 1).unwrap();
            assert_eq!(at(1), CalcValue::Text(format!("{period}!")));
            assert_eq!(at(2), CalcValue::Number(10.0 - days));
            assert_eq!(at(3), CalcValue::Number(2026.0));
            assert_eq!(at(4), CalcValue::Text("Settings[Period]".into()));
            assert!(b.broken_formulas().is_empty());
        }
        assert!(!b.set_settings(values("Q3", -1.5)), "nothing new");
    }

    #[test]
    fn a_missing_setting_is_named() {
        let mut b = book(&["=Settings[Branch]"]);
        b.set_settings(values("Q4", 1.0));
        let [(_, why)] = &b.broken_formulas()[..] else {
            panic!("one broken formula");
        };
        assert_eq!(why, "this document has no setting named Branch");
    }

    #[test]
    fn live_values_show_settings() {
        let mut b = CalcWorkbook::new();
        b.set_settings(values("Q4 2026", 1_250_000.0));
        let shown = b.resolve_references(&[
            "Settings[Period]",
            " settings[ Days ahead ]",
            "Settings[As at]",
            "Settings[Branch]",
            "Settings[#All]",
        ]);
        let want = [
            Some("Q4 2026"),
            Some("1250000"),
            Some("31/12/2026"),
            None,
            None,
        ];
        assert_eq!(shown, want.map(|v| v.map(str::to_owned)));
    }

    #[test]
    fn undo_keeps_the_settings_of_now() {
        let mut b = book(&["=Settings[Period]"]);
        b.set_settings(values("Q3", 1.0));
        let before = b.snapshot();
        b.set_settings(values("Q4", 1.0));
        b.restore(&before).unwrap();
        assert_eq!(
            b.value("Sheet1", 1, 1).unwrap(),
            CalcValue::Text("Q4".into())
        );
    }

    #[test]
    fn the_name_is_kept_for_settings_but_an_old_table_wins() {
        let mut b = CalcWorkbook::new();
        assert!(b.check_free_name("settings", None).is_err());
        let spec = crate::TableSpec {
            name: "Settings".into(),
            sheet: "Sheet1".into(),
            header_row: 1,
            left_col: 1,
            columns: vec!["Period".into()],
        };
        b.create_table(spec, vec![vec![CellInput::Text("From the table".into())]])
            .unwrap();
        b.set_settings(values("Q4", 1.0));
        b.evaluate();
        let shown = b.resolve_references(&["Settings[Period]"]);
        assert_eq!(shown, [Some("From the table".to_owned())]);
    }
}
