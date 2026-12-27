//! The documents of a file (`documents.json`, Phase MD): which there are,
//! the groups they sit in, and which one is open.
//!
//! A document is in one group, like a file in a folder. Its text is a
//! [`Document`] in a package part of its own; here it has its id and, if the
//! user gave it one, a name. A file from before Phase MD has no list: it is
//! [`DocumentList::single`], one document in the default group.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::AstError;
use crate::model::{checked_string, random_id};

const MAX_ID: usize = 32;
/// The id of the document that a file without a list holds.
const MAIN_ID: &str = "main";

/// Small letters and digits only: the id is part of an entry's name in the
/// package, where nothing may differ by its capitals alone.
fn is_document_id(s: &str) -> bool {
    (1..=MAX_ID).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

checked_string!(
    /// Identifier of one of a file's documents: 1–32 of `a–z 0–9`.
    DocumentId, is_document_id, "document ids are 1-32 small letters or digits"
);

impl DocumentId {
    /// The document of a file that has no list of them.
    #[must_use]
    pub fn main() -> Self {
        Self(MAIN_ID.to_owned())
    }

    #[must_use]
    pub fn is_main(&self) -> bool {
        self.0 == MAIN_ID
    }

    /// A new random ID (`d` + 24 hex digits).
    ///
    /// # Errors
    /// [`AstError::Random`] if the OS RNG fails.
    pub fn generate() -> Result<Self, AstError> {
        Ok(Self(random_id('d')?))
    }
}

/// `documents.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentList {
    /// The document that shows when the file is opened.
    pub open: DocumentId,
    /// At least one group; a group can be empty.
    pub groups: Vec<DocumentGroup>,
}

/// Documents that belong together, such as "Monthly report".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentGroup {
    /// Capitals don't tell two groups apart.
    pub name: String,
    #[serde(default)]
    pub documents: Vec<DocumentEntry>,
}

/// One document's place in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentEntry {
    pub id: DocumentId,
    /// What the user called it; without one its title is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl DocumentGroup {
    /// Whether this is the group called `name`.
    #[must_use]
    pub fn is_called(&self, name: &str) -> bool {
        self.name.to_lowercase() == name.trim().to_lowercase()
    }
}

fn check_name(name: &str, at: impl FnOnce() -> String) -> Result<(), AstError> {
    let length = name.chars().count();
    if name.trim() != name
        || !(1..=DocumentList::MAX_NAME_CHARS).contains(&length)
        || name.chars().any(char::is_control)
    {
        return Err(AstError::Invalid {
            at: at(),
            reason: "a name is one line of 1 to 100 characters",
        });
    }
    Ok(())
}

impl DocumentList {
    pub const MAX_DOCUMENTS: usize = 200;
    pub const MAX_GROUPS: usize = 100;
    pub const MAX_NAME_CHARS: usize = 100;
    /// The group of a file that has no list.
    pub const DEFAULT_GROUP: &str = "Documents";

    /// One document in the default group.
    #[must_use]
    pub fn single() -> Self {
        Self {
            open: DocumentId::main(),
            groups: vec![DocumentGroup {
                name: Self::DEFAULT_GROUP.to_owned(),
                documents: vec![DocumentEntry {
                    id: DocumentId::main(),
                    name: None,
                }],
            }],
        }
    }

    /// Whether it says no more than a file without a list does.
    #[must_use]
    pub fn is_single(&self) -> bool {
        *self == Self::single()
    }

    /// Every document, group after group.
    pub fn entries(&self) -> impl Iterator<Item = &DocumentEntry> {
        self.groups.iter().flat_map(|g| &g.documents)
    }

    #[must_use]
    pub fn entry(&self, id: &DocumentId) -> Option<&DocumentEntry> {
        self.entries().find(|e| e.id == *id)
    }

    /// Puts a document at the end of the group called `group`, which is made
    /// if there is none; without one, of the open document's group.
    ///
    /// # Errors
    /// [`AstError`] for a bad name, an id that is there already or a full
    /// list; nothing has changed then.
    pub fn add(&mut self, entry: DocumentEntry, group: Option<&str>) -> Result<(), AstError> {
        let mut next = self.clone();
        let place = match group {
            Some(name) => next.groups.iter().position(|g| g.is_called(name)),
            None => next
                .groups
                .iter()
                .position(|g| g.documents.iter().any(|d| d.id == next.open)),
        };
        match place.and_then(|at| next.groups.get_mut(at)) {
            Some(group) => group.documents.push(entry),
            None => next.groups.push(DocumentGroup {
                name: group.unwrap_or(Self::DEFAULT_GROUP).trim().to_owned(),
                documents: vec![entry],
            }),
        }
        next.validate()?;
        *self = next;
        Ok(())
    }

    /// Parses and checks `documents.json`.
    ///
    /// # Errors
    /// [`AstError`] describing the first problem.
    pub fn from_json(json: &[u8]) -> Result<Self, AstError> {
        let list: Self = serde_json::from_slice(json)
            .map_err(|e| AstError::BadList(format!("does not match the schema: {e}")))?;
        list.validate()?;
        Ok(list)
    }

    /// # Errors
    /// [`AstError`] describing the first problem.
    pub fn validate(&self) -> Result<(), AstError> {
        if self.groups.len() > Self::MAX_GROUPS {
            return Err(AstError::Limit("too many groups of documents"));
        }
        if self.entries().count() > Self::MAX_DOCUMENTS {
            return Err(AstError::Limit("too many documents"));
        }
        let mut names = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for (g, group) in self.groups.iter().enumerate() {
            check_name(&group.name, || format!("groups[{g}].name"))?;
            if !names.insert(group.name.to_lowercase()) {
                return Err(AstError::Invalid {
                    at: format!("groups[{g}].name"),
                    reason: "two groups have the same name",
                });
            }
            for (d, entry) in group.documents.iter().enumerate() {
                if let Some(name) = &entry.name {
                    check_name(name, || format!("groups[{g}].documents[{d}].name"))?;
                }
                if !ids.insert(&entry.id) {
                    return Err(AstError::DuplicateId(entry.id.to_string()));
                }
            }
        }
        if !ids.contains(&self.open) {
            return Err(AstError::BadList("the open document is not in it".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn entry(id: &str, name: Option<&str>) -> DocumentEntry {
        DocumentEntry {
            id: DocumentId::new(id).unwrap(),
            name: name.map(str::to_owned),
        }
    }

    #[test]
    fn documents_go_into_groups() {
        let mut list = DocumentList::single();
        assert!(list.is_single() && list.validate().is_ok());
        list.add(entry("a", None), None).unwrap();
        list.add(entry("b", Some("October")), Some(" Monthly "))
            .unwrap();
        list.add(entry("c", None), Some("monthly")).unwrap();
        let shape: Vec<(&str, usize)> = list
            .groups
            .iter()
            .map(|g| (g.name.as_str(), g.documents.len()))
            .collect();
        assert_eq!(shape, [("Documents", 2), ("Monthly", 2)]);
        let json = serde_json::to_vec(&list).unwrap();
        assert_eq!(DocumentList::from_json(&json).unwrap(), list);

        let before = list.clone();
        assert!(list.add(entry("a", None), None).is_err());
        assert!(list.add(entry("d", Some("two\nlines")), None).is_err());
        assert!(list.add(entry("d", None), Some("  ")).is_err());
        assert_eq!(list, before);
    }

    #[test]
    fn a_bad_list_is_refused() {
        for bad in [
            r#"{"open":"a","groups":[]}"#,
            r#"{"open":"b","groups":[{"name":"G","documents":[{"id":"a"}]}]}"#,
            r#"{"open":"a","groups":[{"name":"G","documents":[{"id":"a"},{"id":"a"}]}]}"#,
            r#"{"open":"a","groups":[{"name":"G","documents":[{"id":"a"}]},{"name":"g"}]}"#,
            r#"{"open":"A","groups":[{"name":"G","documents":[{"id":"A"}]}]}"#,
            r#"{"open":"../a","groups":[{"name":"G","documents":[{"id":"../a"}]}]}"#,
            r#"{"open":"a","groups":[{"name":"G","documents":[{"id":"a","path":"x"}]}]}"#,
        ] {
            assert!(DocumentList::from_json(bad.as_bytes()).is_err(), "{bad}");
        }
    }
}
