//! Names that end up inside generated SQL.
//!
//! Two kinds exist and both are validated when parsed, so an invalid name can
//! never reach the compiler:
//!
//! * [`Id`]: source and pipeline IDs chosen by DocuGrid (`[a-z][a-z0-9_]{0,63}`).
//!   They become table/view names such as `"src_sales"`.
//! * [`ColumnName`]: column and output names chosen by users or found in their
//!   files (any language, spaces allowed). They are always emitted as quoted
//!   identifiers with embedded `"` doubled, which is the only escaping DuckDB
//!   applies inside a quoted identifier.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::PipelineError;

/// Longest column or output name, in characters.
pub const MAX_COLUMN_NAME_CHARS: usize = 128;
/// Longest source or pipeline ID, in bytes.
pub const MAX_ID_LEN: usize = 64;

/// A source or pipeline ID: lower-case ASCII letter, then letters, digits or `_`.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Id(String);

impl Id {
    /// Validates an ID.
    pub fn new(s: &str) -> Result<Self, PipelineError> {
        let err = |reason| PipelineError::Name {
            name: s.chars().take(80).collect(),
            reason,
        };
        if s.is_empty() || s.len() > MAX_ID_LEN {
            return Err(err("IDs are 1 to 64 characters"));
        }
        let mut chars = s.chars();
        if !chars.next().is_some_and(|c| c.is_ascii_lowercase()) {
            return Err(err("IDs start with a lower-case letter a-z"));
        }
        if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            return Err(err("IDs use only a-z, 0-9 and _"));
        }
        Ok(Self(s.to_owned()))
    }

    /// The ID as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The DuckDB table/view name a source with this ID is registered under.
    #[must_use]
    pub fn source_table(&self) -> String {
        format!("src_{}", self.0)
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::new(&s).map_err(serde::de::Error::custom)
    }
}

/// A column or output name (user data, any script).
///
/// Refused: empty or whitespace-only names, more than 128 characters, any
/// control character (including NUL, tab and line breaks), Unicode
/// bidirectional overrides and isolates (they make a name display differently
/// from what it is), and the private/unassigned noncharacters U+FFFE/U+FFFF.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ColumnName(String);

impl ColumnName {
    /// Validates a column name.
    pub fn new(s: &str) -> Result<Self, PipelineError> {
        let err = |reason| PipelineError::Name {
            name: s.chars().take(80).collect(),
            reason,
        };
        if s.trim().is_empty() {
            return Err(err("names cannot be empty"));
        }
        if s.chars().count() > MAX_COLUMN_NAME_CHARS {
            return Err(err("names are at most 128 characters"));
        }
        for c in s.chars() {
            if c.is_control() {
                return Err(err("names cannot contain control characters"));
            }
            if matches!(
                c,
                '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FFFE}' | '\u{FFFF}'
            ) {
                return Err(err("names cannot contain direction overrides"));
            }
        }
        Ok(Self(s.to_owned()))
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name as a DuckDB quoted identifier: `"` + name with `"` doubled + `"`.
    #[must_use]
    pub fn quoted(&self) -> String {
        quote_ident(&self.0)
    }
}

/// Quotes any text as a DuckDB identifier.
#[must_use]
pub fn quote_ident(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        if c == '"' {
            out.push('"');
        }
        out.push(c);
    }
    out.push('"');
    out
}

impl fmt::Debug for ColumnName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl fmt::Display for ColumnName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for ColumnName {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ColumnName {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::new(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn ids() {
        assert!(Id::new("sales_2026").is_ok());
        for bad in [
            "",
            "Sales",
            "1abc",
            "a-b",
            "a b",
            "a;drop",
            "ä",
            &"a".repeat(65),
        ] {
            assert!(Id::new(bad).is_err(), "{bad:?} accepted");
        }
    }

    #[test]
    fn column_names() {
        for good in ["Amount", "মোট ঋণ", "المبلغ", "Net \"profit\"", "a]b"] {
            assert!(ColumnName::new(good).is_ok(), "{good:?} refused");
        }
        for bad in ["", "  ", "a\0b", "a\nb", "a\u{202E}b", &"x".repeat(129)] {
            assert!(ColumnName::new(bad).is_err(), "{bad:?} accepted");
        }
    }

    #[test]
    fn quoting_doubles_quotes() {
        let n = ColumnName::new(r#"x" FROM t; COPY (SELECT 1) TO 'y'; --"#).unwrap();
        assert_eq!(n.quoted(), r#""x"" FROM t; COPY (SELECT 1) TO 'y'; --""#);
    }
}
