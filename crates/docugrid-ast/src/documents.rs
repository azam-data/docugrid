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

/// Documents taken out of the list ([`DocumentList::remove`],
/// [`DocumentList::remove_group`]) and where they stood, to put them back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    group: String,
    group_at: usize,
    /// Each with its place in the group.
    documents: Vec<(usize, DocumentEntry)>,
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

    /// Where a document is: the place of its group and its place in it.
    #[must_use]
    pub fn place(&self, id: &DocumentId) -> Option<(usize, usize)> {
        self.groups.iter().enumerate().find_map(|(g, group)| {
            let at = group.documents.iter().position(|d| d.id == *id)?;
            Some((g, at))
        })
    }

    fn place_of(&self, id: &DocumentId) -> Result<(usize, usize), AstError> {
        self.place(id)
            .ok_or_else(|| AstError::BadList("that document is not in it".into()))
    }

    fn group_place(&self, name: &str) -> Result<usize, AstError> {
        let place = self.groups.iter().position(|g| g.is_called(name));
        place.ok_or_else(|| AstError::BadList(format!("there is no group named {}", name.trim())))
    }

    /// Does `change` if the list is a good one after it; else nothing has
    /// changed.
    fn change<T>(
        &mut self,
        change: impl FnOnce(&mut Self) -> Result<T, AstError>,
    ) -> Result<T, AstError> {
        let mut next = self.clone();
        let out = change(&mut next)?;
        next.validate()?;
        *self = next;
        Ok(out)
    }

    /// Puts a document at the end of the group called `group`, which is made
    /// if there is none; without one, of the open document's group.
    ///
    /// # Errors
    /// [`AstError`] for a bad name, an id that is there already or a full
    /// list; nothing has changed then.
    pub fn add(&mut self, entry: DocumentEntry, group: Option<&str>) -> Result<(), AstError> {
        self.change(|next| {
            let own = next.place(&next.open).map(|(g, _)| g);
            next.put(entry, group, own, usize::MAX);
            Ok(())
        })
    }

    /// Puts `entry` in the group called `name`, made if there is none, or
    /// without a name in the group at `own`; at place `at` or at its end.
    fn put(&mut self, entry: DocumentEntry, name: Option<&str>, own: Option<usize>, at: usize) {
        let place = match name {
            Some(name) => self.groups.iter().position(|g| g.is_called(name)),
            None => own,
        };
        match place.and_then(|g| self.groups.get_mut(g)) {
            Some(group) => group.documents.insert(at.min(group.documents.len()), entry),
            None => self.groups.push(DocumentGroup {
                name: name.unwrap_or(Self::DEFAULT_GROUP).trim().to_owned(),
                documents: vec![entry],
            }),
        }
    }

    /// Calls a document `name`, or by its title again.
    ///
    /// # Errors
    /// [`AstError`] for a bad name or a document that isn't in the list;
    /// nothing has changed then, as with every change below.
    pub fn rename(&mut self, id: &DocumentId, name: Option<String>) -> Result<(), AstError> {
        self.change(|next| {
            let (g, d) = next.place_of(id)?;
            next.groups[g].documents[d].name = name;
            Ok(())
        })
    }

    /// Moves a document to the group called `group`, made if there is none:
    /// to place `at` there, counted without it, or to the end.
    ///
    /// # Errors
    /// As for [`DocumentList::rename`].
    pub fn move_to(
        &mut self,
        id: &DocumentId,
        group: &str,
        at: Option<usize>,
    ) -> Result<(), AstError> {
        self.change(|next| {
            let (g, d) = next.place_of(id)?;
            let entry = next.groups[g].documents.remove(d);
            next.put(entry, Some(group), None, at.unwrap_or(usize::MAX));
            Ok(())
        })
    }

    /// Adds an empty group at the end.
    ///
    /// # Errors
    /// [`AstError`] for a bad name or one that a group has.
    pub fn add_group(&mut self, name: &str) -> Result<(), AstError> {
        self.change(|next| {
            next.groups.push(DocumentGroup {
                name: name.trim().to_owned(),
                documents: Vec::new(),
            });
            Ok(())
        })
    }

    /// # Errors
    /// [`AstError`] for no such group, a bad name or one that another has.
    pub fn rename_group(&mut self, name: &str, to: &str) -> Result<(), AstError> {
        self.change(|next| {
            let g = next.group_place(name)?;
            to.trim().clone_into(&mut next.groups[g].name);
            Ok(())
        })
    }

    /// Moves a group to place `at` among the groups, counted without it.
    ///
    /// # Errors
    /// [`AstError`] for no such group.
    pub fn move_group(&mut self, name: &str, at: usize) -> Result<(), AstError> {
        self.change(|next| {
            let g = next.group_place(name)?;
            let group = next.groups.remove(g);
            next.groups.insert(at.min(next.groups.len()), group);
            Ok(())
        })
    }

    /// Takes a document out of the list.
    ///
    /// # Errors
    /// [`AstError`] if it is the open one or isn't in the list.
    pub fn remove(&mut self, id: &DocumentId) -> Result<Removed, AstError> {
        self.change(|next| {
            let (g, d) = next.place_of(id)?;
            let group = &mut next.groups[g];
            Ok(Removed {
                documents: vec![(d, group.documents.remove(d))],
                group: group.name.clone(),
                group_at: g,
            })
        })
    }

    /// Takes a group out of the list, with its documents.
    ///
    /// # Errors
    /// [`AstError`] if the open document is in it or there is no such group.
    pub fn remove_group(&mut self, name: &str) -> Result<Removed, AstError> {
        self.change(|next| {
            let g = next.group_place(name)?;
            let group = next.groups.remove(g);
            Ok(Removed {
                group: group.name,
                group_at: g,
                documents: group.documents.into_iter().enumerate().collect(),
            })
        })
    }

    /// Puts back what was taken out, in its place as far as that is still
    /// there.
    ///
    /// # Errors
    /// [`AstError`] when the list has become too long for it.
    pub fn put_back(&mut self, removed: Removed) -> Result<(), AstError> {
        self.change(|next| {
            if next.group_place(&removed.group).is_err() {
                let group = DocumentGroup {
                    name: removed.group.clone(),
                    documents: Vec::new(),
                };
                let at = removed.group_at.min(next.groups.len());
                next.groups.insert(at, group);
            }
            for (at, entry) in removed.documents {
                next.put(entry, Some(&removed.group), None, at);
            }
            Ok(())
        })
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

    fn shape(list: &DocumentList) -> String {
        let group = |g: &DocumentGroup| {
            let ids: Vec<&str> = g.documents.iter().map(|d| d.id.as_str()).collect();
            format!("{}: {}", g.name, ids.join(" "))
        };
        list.groups.iter().map(group).collect::<Vec<_>>().join("; ")
    }

    #[test]
    fn documents_and_groups_are_moved_renamed_and_put_back() {
        let id = |s: &str| DocumentId::new(s).unwrap();
        let mut list = DocumentList::single();
        for name in ["a", "b"] {
            list.add(entry(name, None), None).unwrap();
        }
        list.move_to(&id("b"), "documents", Some(0)).unwrap();
        list.move_to(&id("a"), " Memos ", None).unwrap();
        assert_eq!(shape(&list), "Documents: b main; Memos: a");
        list.rename(&id("a"), Some("October".into())).unwrap();
        list.add_group("Empty").unwrap();
        list.move_group("empty", 0).unwrap();
        list.rename_group("MEMOS", "Board memos").unwrap();
        let all = "Empty: ; Documents: b main; Board memos: a";
        assert_eq!(shape(&list), all);

        let before = list.clone();
        assert!(list.rename_group("Empty", "documents").is_err());
        assert!(list.rename(&id("a"), Some(" ".into())).is_err());
        assert!(list.move_to(&id("x"), "Empty", None).is_err());
        assert!(list.move_group("None", 0).is_err());
        // Not the open one.
        assert!(list.remove(&id("main")).is_err());
        assert!(list.remove_group("Documents").is_err());
        assert_eq!(list, before);

        let one = list.remove(&id("b")).unwrap();
        let group = list.remove_group("Board memos").unwrap();
        assert_eq!(shape(&list), "Empty: ; Documents: main");
        list.put_back(group).unwrap();
        list.put_back(one).unwrap();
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
