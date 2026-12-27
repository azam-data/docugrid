//! A document's settings (Phase MD): named values, such as the period of a
//! report, that live values (`Settings[Period]`), Calc formulas and the steps
//! of Data views read. The file's data is shared by its documents; the
//! settings are each document's own, so that the same view gives each one its
//! own numbers.

use serde::{Deserialize, Serialize};

use crate::AstError;

/// The name that references to a setting start with, as if the settings were
/// a Calc table: `Settings[Period]`.
pub const SETTINGS_TABLE: &str = "Settings";

/// One named value of a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Setting {
    /// Letters, digits, spaces, `_` and `.`; at most 60 characters. Capitals
    /// make no difference.
    pub name: String,
    pub value: SettingValue,
}

/// What a setting holds: `{"type": "text", "value": "Q4 2026"}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SettingValue {
    /// At most 255 characters.
    Text(String),
    Number(f64),
    /// `YYYY-MM-DD`.
    Date(String),
}

// JSON has no NaN and `validate` refuses one, so a number equals itself.
impl Eq for SettingValue {}

impl Setting {
    pub const MAX_SETTINGS: usize = 100;
    pub const MAX_NAME_CHARS: usize = 60;
    /// What Excel takes as text in a formula.
    pub const MAX_TEXT_CHARS: usize = 255;

    /// Whether `name` names this setting.
    #[must_use]
    pub fn is_called(&self, name: &str) -> bool {
        same_name(&self.name, name)
    }

    fn validate(&self) -> Result<(), AstError> {
        let bad = |why: String| Err(AstError::Setting(why));
        let name = &self.name;
        let shown: String = name.chars().take(Self::MAX_NAME_CHARS).collect();
        if name.trim() != name || name.is_empty() || shown != *name {
            return bad(format!(
                "a setting's name has 1 to {} characters and no space at its ends",
                Self::MAX_NAME_CHARS
            ));
        }
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '.'))
        {
            return bad(format!(
                "the setting name {shown:?} may only hold letters, digits, spaces, _ and full stops"
            ));
        }
        match &self.value {
            SettingValue::Text(text) => {
                if text.chars().count() > Self::MAX_TEXT_CHARS || text.chars().any(char::is_control)
                {
                    return bad(format!(
                        "the text of {name} is one line of at most {} characters",
                        Self::MAX_TEXT_CHARS
                    ));
                }
            }
            SettingValue::Number(n) => {
                if !n.is_finite() {
                    return bad(format!("{name} is not a number"));
                }
            }
            SettingValue::Date(date) => {
                if date_parts(date).is_none() {
                    return bad(format!("{name} is not a date written as YYYY-MM-DD"));
                }
            }
        }
        Ok(())
    }
}

/// Whether two names are of one setting.
#[must_use]
fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The setting `name` among `settings`.
#[must_use]
pub fn setting<'a>(settings: &'a [Setting], name: &str) -> Option<&'a Setting> {
    settings.iter().find(|s| s.is_called(name))
}

/// Year, month and day of a real `YYYY-MM-DD` date from the year 1900 on, as
/// Calc counts them.
#[must_use]
pub fn date_parts(date: &str) -> Option<(i32, u8, u8)> {
    let [year, month, day] = date.split('-').collect::<Vec<_>>()[..] else {
        return None;
    };
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    if !(digits(year, 4) && digits(month, 2) && digits(day, 2)) {
        return None;
    }
    let (year, month, day): (i32, u8, u8) =
        (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        1..=12 => 31,
        _ => return None,
    };
    (year >= 1900 && (1..=days).contains(&day)).then_some((year, month, day))
}

/// Checks a document's settings: each valid, no name twice.
pub(crate) fn validate_settings(settings: &[Setting]) -> Result<(), AstError> {
    if settings.len() > Setting::MAX_SETTINGS {
        return Err(AstError::Limit("too many document settings"));
    }
    for (i, s) in settings.iter().enumerate() {
        s.validate()?;
        if setting(&settings[..i], &s.name).is_some() {
            return Err(AstError::Setting(format!(
                "two settings are named {}",
                s.name
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn text(name: &str, value: &str) -> Setting {
        Setting {
            name: name.into(),
            value: SettingValue::Text(value.into()),
        }
    }

    #[test]
    fn settings_are_checked() {
        let date = |d: &str| Setting {
            name: "As at".into(),
            value: SettingValue::Date(d.into()),
        };
        validate_settings(&[text("Period", "Q4 2026"), date("2028-02-29")]).unwrap();
        for bad in [
            vec![text("Period", "a"), text("period", "b")],
            vec![text("", "a")],
            vec![text(" Period", "a")],
            vec![text("A]B", "a")],
            vec![text("Period", "a\nb")],
            vec![text("Period", &"a".repeat(256))],
            vec![date("2026-02-29")],
            vec![date("2026-13-01")],
            vec![date("+026-01-01")],
            vec![date("1899-12-31")],
        ] {
            assert!(validate_settings(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn values_are_written_with_their_type() {
        let json = serde_json::to_string(&text("Period", "Q4")).unwrap();
        assert_eq!(
            json,
            r#"{"name":"Period","value":{"type":"text","value":"Q4"}}"#
        );
    }
}
