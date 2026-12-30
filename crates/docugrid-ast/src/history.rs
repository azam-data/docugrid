//! Undo/redo over atomic transactions.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::{AstError, Block, Command, Document, comments};

/// Default number of undo steps kept.
pub const DEFAULT_HISTORY_LIMIT: usize = 500;

/// A number higher than any given before: which of two changes came first,
/// also when they are not in the same [`History`].
#[must_use]
pub fn next_stamp() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A user-level edit: one or more commands applied all-or-nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    /// Shown in the UI as "Undo <label>".
    pub label: String,
    pub commands: Vec<Command>,
    /// Consecutive transactions with the same key merge into one undo step
    /// (e.g. typing in one paragraph: `"type:<block id>"`).
    pub coalesce: Option<String>,
}

impl Transaction {
    /// A transaction with one command.
    #[must_use]
    pub fn single(label: impl Into<String>, command: Command) -> Self {
        Self {
            label: label.into(),
            commands: vec![command],
            coalesce: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    label: String,
    /// Commands that reverse the step, in application order.
    inverse: Vec<Command>,
    coalesce: Option<String>,
    /// When it was made ([`next_stamp`]); undone and made again it keeps it.
    at: u64,
}

/// Undo and redo stacks for one open document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    limit: usize,
    /// Steps dropped from the bottom of a full undo stack.
    dropped: usize,
    /// Transactions applied since the document was opened.
    applied: u64,
    /// When the last of them was ([`next_stamp`]).
    changed: u64,
}

impl Default for History {
    fn default() -> Self {
        Self::new(DEFAULT_HISTORY_LIMIT)
    }
}

/// Applies `commands` in order; if any fails, rolls back the ones already
/// applied and returns the error, leaving `doc` exactly as it was.
fn apply_atomic(doc: &mut Document, commands: Vec<Command>) -> Result<Vec<Command>, AstError> {
    let mut undo_steps: Vec<Vec<Command>> = Vec::with_capacity(commands.len());
    for command in commands {
        match command.apply(doc) {
            Ok(inverse) => undo_steps.push(inverse),
            Err(err) => {
                roll_back(doc, undo_steps);
                return Err(err);
            }
        }
    }
    // A block put in, taken out or moved in a free-layout section must come
    // with the change to its frames, in the same transaction.
    if let Err(err) = crate::canvas::check_canvases(doc) {
        roll_back(doc, undo_steps);
        return Err(err);
    }
    Ok(undo_steps.into_iter().rev().flatten().collect())
}

fn roll_back(doc: &mut Document, undo_steps: Vec<Vec<Command>>) {
    for inverse in undo_steps.into_iter().rev() {
        for c in inverse {
            // An inverse of a just-applied command cannot fail; if it ever
            // did, the document would be corrupt, so stop loudly rather than
            // continue silently.
            if let Err(e) = c.apply(doc) {
                unreachable!("rollback failed: {e}");
            }
        }
    }
}

impl History {
    /// Empty history keeping at most `limit` undo steps (minimum 1).
    #[must_use]
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: limit.max(1),
            dropped: 0,
            applied: 0,
            changed: 0,
        }
    }

    /// Applies a transaction and records it for undo. Clears the redo stack.
    ///
    /// # Errors
    /// The first failing command's error; the document is then unchanged.
    pub fn apply(&mut self, doc: &mut Document, tx: Transaction) -> Result<(), AstError> {
        let comments = comments::before_removal(doc, &tx.commands);
        let mut inverse = apply_atomic(doc, tx.commands)?;
        let mut taken_back = apply_atomic(doc, comments::follow_words(doc, comments))?;
        taken_back.append(&mut inverse);
        let mut inverse = taken_back;
        self.redo.clear();
        self.applied += 1;
        self.changed = next_stamp();
        if let (Some(key), Some(top)) = (&tx.coalesce, self.undo.last_mut())
            && top.coalesce.as_ref() == Some(key)
        {
            // Undoing the merged step: first undo this edit, then the earlier ones.
            inverse.append(&mut top.inverse);
            top.inverse = inverse;
            return Ok(());
        }
        self.undo.push(Entry {
            label: tx.label,
            inverse,
            coalesce: tx.coalesce,
            at: self.changed,
        });
        if self.undo.len() > self.limit {
            let excess = self.undo.len() - self.limit;
            self.undo.drain(..excess);
            self.dropped += excess;
        }
        Ok(())
    }

    /// Undoes the last step. Returns `false` if there was nothing to undo.
    ///
    /// # Errors
    /// Only if the document was changed outside this history.
    pub fn undo(&mut self, doc: &mut Document) -> Result<bool, AstError> {
        let Some(entry) = self.undo.pop() else {
            return Ok(false);
        };
        match apply_atomic(doc, entry.inverse.clone()) {
            Ok(redo) => {
                self.redo.push(Entry {
                    label: entry.label,
                    inverse: redo,
                    coalesce: None,
                    at: entry.at,
                });
                Ok(true)
            }
            Err(e) => {
                self.undo.push(entry);
                Err(e)
            }
        }
    }

    /// Redoes the last undone step. Returns `false` if there was nothing to redo.
    ///
    /// # Errors
    /// Only if the document was changed outside this history.
    pub fn redo(&mut self, doc: &mut Document) -> Result<bool, AstError> {
        let Some(entry) = self.redo.pop() else {
            return Ok(false);
        };
        match apply_atomic(doc, entry.inverse.clone()) {
            Ok(undo) => {
                self.undo.push(Entry {
                    label: entry.label,
                    inverse: undo,
                    coalesce: None,
                    at: entry.at,
                });
                Ok(true)
            }
            Err(e) => {
                self.redo.push(entry);
                Err(e)
            }
        }
    }

    /// Ends typing coalescing, so the next edit starts a new undo step
    /// (call on blur, cursor jump, or after a pause).
    pub fn seal_step(&mut self) {
        if let Some(top) = self.undo.last_mut() {
            top.coalesce = None;
        }
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Label of the step `undo` would reverse.
    #[must_use]
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|e| e.label.as_str())
    }

    /// Label of the step `redo` would re-apply.
    #[must_use]
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|e| e.label.as_str())
    }

    /// Number of undo steps held.
    #[must_use]
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// Where the document stands in its line of undo steps: one more after
    /// each step, one less after each undo. Unlike [`Self::undo_depth`] it
    /// keeps counting when the oldest steps are dropped, so a change kept
    /// outside the document can note which step it came after.
    #[must_use]
    pub fn position(&self) -> usize {
        self.dropped + self.undo.len()
    }

    /// Transactions applied so far; undo and redo don't count. While it stays
    /// the same, what was undone can still be redone.
    #[must_use]
    pub fn applied(&self) -> u64 {
        self.applied
    }

    /// Changes every block that a step puts back, the way the document's own
    /// blocks were just changed outside this history: a table renamed in
    /// Calc keeps its new name when an earlier step is undone.
    pub fn edit_blocks(&mut self, f: &mut dyn FnMut(&mut Block)) {
        let steps = self.undo.iter_mut().chain(&mut self.redo);
        for command in steps.flat_map(|e| &mut e.inverse) {
            match command {
                Command::InsertSection { section, .. } => {
                    section.blocks.iter_mut().for_each(&mut *f)
                }
                Command::InsertBlock { block, .. } | Command::ReplaceBlock { block } => f(block),
                Command::SaveText { text, .. } => text.blocks.iter_mut().for_each(&mut *f),
                _ => {}
            }
        }
    }

    /// When the step that [`Self::undo`] reverses was made.
    #[must_use]
    pub fn undo_at(&self) -> Option<u64> {
        self.undo.last().map(|e| e.at)
    }

    /// When the step that [`Self::redo`] makes again was made.
    #[must_use]
    pub fn redo_at(&self) -> Option<u64> {
        self.redo.last().map(|e| e.at)
    }

    /// When the last new step was made; 0 when none was.
    #[must_use]
    pub fn changed(&self) -> u64 {
        self.changed
    }

    /// Forgets the steps made at `at` and before: they can't be undone any
    /// more, as what else the one made at `at` changed can't be.
    pub fn forget_until(&mut self, at: u64) {
        let gone = self.undo.partition_point(|e| e.at <= at);
        self.undo.drain(..gone);
        self.dropped += gone;
    }

    /// Forgets the undone steps: something else changed since.
    pub fn clear_redo(&mut self) {
        self.redo.clear();
    }

    /// Forgets everything (e.g. after reverting to the saved file).
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}
