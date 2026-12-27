//! How the items of a list are marked (Phase 12): which numbers, letters or
//! bullets each level has, and where the numbers start.
//!
//! A list that says nothing looks as lists always did ([`Marker::usual`]).
//! What draws a list asks [`ListLook::marker`] for each level and
//! [`Document::list_starts`] for the first number, so only this file knows
//! what a list "takes on" from the one above it.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::AstError;
use crate::model::{BlockContent, BlockId, Document};

/// What counts the items of a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counting {
    /// 1, 2, 3
    Numbers,
    /// a, b, c
    SmallLetters,
    /// A, B, C
    Capitals,
    /// i, ii, iii
    SmallRoman,
    /// I, II, III
    Roman,
}

impl Counting {
    /// The first number, as it is written in a [`Marker`].
    #[must_use]
    pub const fn first(self) -> char {
        match self {
            Self::Numbers => '1',
            Self::SmallLetters => 'a',
            Self::Capitals => 'A',
            Self::SmallRoman => 'i',
            Self::Roman => 'I',
        }
    }

    fn from_first(c: char) -> Option<Self> {
        [
            Self::Numbers,
            Self::SmallLetters,
            Self::Capitals,
            Self::SmallRoman,
            Self::Roman,
        ]
        .into_iter()
        .find(|k| k.first() == c)
    }
}

/// What stands around a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signs {
    /// `1.`
    Dot,
    /// `1)`
    Bracket,
    /// `(1)`
    Brackets,
}

/// What stands before the items of one level of a list. In the file it is
/// written as the first item's: `1.`, `a)`, `(i)`, `1.1`, or the bullet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(with = "String")
)]
pub enum Marker {
    Number(Counting, Signs),
    /// The numbers of the levels above, then its own: `2.1.3`.
    Outline,
    Bullet(char),
}

impl Marker {
    /// The marker written as `s`.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        if s == "1.1" {
            return Some(Self::Outline);
        }
        let mut chars = s.chars();
        let one = chars.next().filter(|_| chars.next().is_none());
        if let Some(c) = one {
            return is_bullet(c).then_some(Self::Bullet(c));
        }
        let (inner, signs) = if let Some(s) = s.strip_suffix('.') {
            (s, Signs::Dot)
        } else {
            let s = s.strip_suffix(')')?;
            match s.strip_prefix('(') {
                Some(s) => (s, Signs::Brackets),
                None => (s, Signs::Bracket),
            }
        };
        let mut chars = inner.chars();
        let first = chars.next().filter(|_| chars.next().is_none())?;
        Counting::from_first(first).map(|k| Self::Number(k, signs))
    }

    /// Whether it numbers the items.
    #[must_use]
    pub const fn is_number(self) -> bool {
        !matches!(self, Self::Bullet(_))
    }

    /// What a level has when the list doesn't say.
    #[must_use]
    pub const fn usual(ordered: bool, level: usize) -> Self {
        if ordered {
            return Self::Number(Counting::Numbers, Signs::Dot);
        }
        Self::Bullet(match level % 3 {
            0 => '•',
            1 => '‣',
            _ => '–',
        })
    }
}

/// Whether `c` can be a bullet: a sign that shows by itself.
fn is_bullet(c: char) -> bool {
    let unseen = c.is_whitespace()
        || c.is_control()
        || matches!(c, '\u{AD}' | '\u{300}'..='\u{36F}' | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{20D0}'..='\u{20FF}'
            | '\u{E000}'..='\u{F8FF}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFF0}'..='\u{FFFF}'
            | '\u{E0000}'..);
    !unseen && !c.is_alphanumeric()
}

impl fmt::Display for Marker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(k, Signs::Dot) => write!(f, "{}.", k.first()),
            Self::Number(k, Signs::Bracket) => write!(f, "{})", k.first()),
            Self::Number(k, Signs::Brackets) => write!(f, "({})", k.first()),
            Self::Outline => f.write_str("1.1"),
            Self::Bullet(c) => write!(f, "{c}"),
        }
    }
}

impl From<Marker> for String {
    fn from(m: Marker) -> Self {
        m.to_string()
    }
}

impl TryFrom<String> for Marker {
    type Error = AstError;

    fn try_from(s: String) -> Result<Self, AstError> {
        Self::parse(&s).ok_or(AstError::Invalid {
            at: "look.markers".into(),
            reason: "a marker is one sign, or 1, a, A, i or I with a full stop or brackets (1. a) (i)), or 1.1",
        })
    }
}

/// How a list's items are marked; empty for the report's own look.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ListLook {
    /// Each level's, the list's own items first. A level that isn't here is
    /// automatic; below `1.1` it is `1.1` too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    /// The first item's number, 1 to 9999; left out, 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u16>,
    /// The numbers go on from the nearest list above whose own items are
    /// numbered in the same way.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub continues: bool,
}

impl ListLook {
    /// As many levels as a list can have.
    pub const MAX_LEVELS: usize = 8;
    pub const MAX_START: u16 = 9999;

    #[must_use]
    pub fn is_auto(&self) -> bool {
        *self == Self::default()
    }

    /// What the items at `level` (0: the list's own) have before them.
    #[must_use]
    pub fn marker(&self, ordered: bool, level: usize) -> Marker {
        match (self.markers.get(level), self.markers.last()) {
            (Some(m), _) => *m,
            (None, Some(Marker::Outline)) => Marker::Outline,
            _ => Marker::usual(ordered, level),
        }
    }

    /// What is wrong with it, for a list that is `ordered` or not.
    pub(crate) fn problem(&self, ordered: bool) -> Option<&'static str> {
        if self.markers.len() > Self::MAX_LEVELS {
            return Some("a list has at most 8 levels");
        }
        if self
            .markers
            .first()
            .is_some_and(|m| m.is_number() != ordered)
        {
            return Some("the first marker is a number in a numbered list, a bullet in another");
        }
        if !ordered && (self.start.is_some() || self.continues) {
            return Some("only a numbered list starts at a number or goes on from another");
        }
        if self
            .start
            .is_some_and(|n| !(1..=Self::MAX_START).contains(&n))
        {
            return Some("a list starts at 1 to 9999");
        }
        if self.start.is_some() && self.continues {
            return Some("a list starts at a number or goes on from the one above, not both");
        }
        None
    }
}

impl Document {
    /// The first number of each numbered list that doesn't start at 1.
    #[must_use]
    pub fn list_starts(&self) -> BTreeMap<&BlockId, u32> {
        // The number after the last list's, by how its items are numbered.
        let mut next: Vec<(Marker, u32)> = Vec::new();
        let mut starts = BTreeMap::new();
        for block in self.sections.iter().flat_map(|s| &s.blocks) {
            let BlockContent::List {
                ordered: true,
                look,
                items,
            } = &block.content
            else {
                continue;
            };
            let marker = look.marker(true, 0);
            let at = next.iter().position(|(m, _)| *m == marker);
            let above = at.filter(|_| look.continues).map(|i| next[i].1);
            let start = look.start.map(u32::from).or(above).unwrap_or(1);
            if start != 1 {
                starts.insert(&block.id, start);
            }
            let after = start.saturating_add(u32::try_from(items.len()).unwrap_or(u32::MAX));
            match at {
                Some(i) => next[i].1 = after,
                None => next.push((marker, after)),
            }
        }
        starts
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn markers_are_written_as_their_first_item() {
        for s in [
            "1.", "1)", "(1)", "a.", "a)", "(a)", "A.", "i)", "(I)", "1.1", "•", "–", "✓", "*",
        ] {
            assert_eq!(Marker::parse(s).unwrap().to_string(), s);
        }
        for s in [
            "", "1", "a", "2.", "1.1.", "((1)", "(1.", "ab", "••", " ", "\u{200B}", "ক",
        ] {
            assert_eq!(Marker::parse(s), None, "{s:?}");
        }
    }

    #[test]
    fn a_level_that_says_nothing_is_automatic() {
        let look = |markers: &[&str]| ListLook {
            markers: markers.iter().map(|m| Marker::parse(m).unwrap()).collect(),
            ..ListLook::default()
        };
        let at = |l: &ListLook, ordered, level| l.marker(ordered, level).to_string();
        assert_eq!(at(&look(&["a)", "–"]), true, 1), "–");
        assert_eq!(at(&look(&["a)", "–"]), true, 2), "1.");
        assert_eq!(at(&look(&["1.1"]), true, 5), "1.1");
        assert_eq!(at(&look(&[]), false, 1), "‣");
        assert!(look(&["•"]).problem(true).is_some());
        assert!(look(&["1."]).problem(true).is_none());
    }

    #[test]
    fn numbers_go_on_from_the_list_above_of_the_same_kind() {
        let list = |id: &str, look: &str, items: usize| {
            let items = vec![r#"{"inlines":[]}"#; items].join(",");
            format!(
                r#"{{"id":"{id}","content":{{"type":"list","ordered":true,"look":{look},"items":[{items}]}}}}"#
            )
        };
        let blocks = [
            list("one", r#"{"start":4}"#, 3),
            list("letters", r#"{"markers":["a)"]}"#, 2),
            list("plain", "{}", 1),
            list("on", r#"{"continues":true}"#, 2),
            list("on2", r#"{"continues":true}"#, 1),
            list("letters2", r#"{"markers":["a)"],"continues":true}"#, 2),
            list("roman", r#"{"markers":["i."],"continues":true}"#, 2),
        ];
        let doc = format!(
            r#"{{"schema_version":1,"title":"T","sections":[{{"id":"s","master_page":"Report Body","blocks":[{}]}}]}}"#,
            blocks.join(",")
        );
        let doc = Document::from_json(doc.as_bytes()).unwrap();
        let starts: Vec<_> = doc
            .list_starts()
            .into_iter()
            .map(|(id, n)| (id.to_string(), n))
            .collect();
        let want = [("letters2", 3), ("on", 2), ("on2", 4), ("one", 4)];
        assert_eq!(starts, want.map(|(id, n)| (id.to_string(), n)));
    }
}
