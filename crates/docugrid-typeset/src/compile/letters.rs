//! Letters that the report uses and the cut-down copy of its font, kept in
//! the file, hasn't (Phase 17). They are set in Noto Sans, and the report
//! says so: nothing changes its look silently.

use std::collections::{BTreeMap, BTreeSet};

use docugrid_ast::Marks;

use super::Ctx;
use crate::cutfont::in_ranges;

/// The most letters named in the note.
const NAMED: usize = 12;

/// The letters beyond English of the text seen so far, by its font.
#[derive(Debug, Default)]
pub(super) struct Letters {
    /// In the document font.
    plain: BTreeSet<char>,
    /// In a font of their own.
    marked: BTreeMap<String, BTreeSet<char>>,
}

impl Ctx<'_> {
    /// Notes the letters of a text with `marks`. Costs nothing for a report
    /// whose fonts are all whole.
    pub(super) fn note_letters(&mut self, t: &str, marks: &Marks) {
        if self.input.fonts.left_out.is_empty() {
            return;
        }
        let letters = match &marks.font {
            Some(font) => self.letters.marked.entry(font.clone()).or_default(),
            None => &mut self.letters.plain,
        };
        for c in t.chars().filter(|c| !c.is_ascii()) {
            letters.insert(c);
            if marks.small_caps {
                letters.extend(c.to_uppercase());
            }
        }
    }

    /// A note for each font whose copy lacks letters that the report has.
    /// `markup` has all its text; what was not [noted](Self::note_letters)
    /// (tables, page headers) is in the document font.
    pub(super) fn note_left_out(&mut self, markup: &str) {
        for (family, left_out) in &self.input.fonts.left_out {
            let mut found: BTreeSet<char> = BTreeSet::new();
            if self.input.theme.typography.font.as_ref() == Some(family) {
                let elsewhere = |c: &char| {
                    !self.letters.plain.contains(c)
                        && self.letters.marked.values().any(|l| l.contains(c))
                };
                found.extend(
                    markup
                        .chars()
                        .filter(|c| !c.is_ascii())
                        .filter(|c| !elsewhere(c)),
                );
                found.extend(&self.letters.plain);
            }
            found.extend(self.letters.marked.get(family).into_iter().flatten());
            found.retain(|c| in_ranges(left_out, *c));
            if found.is_empty() {
                continue;
            }
            let more = found.len().saturating_sub(NAMED);
            let mut names: Vec<String> = found.iter().take(NAMED).map(char::to_string).collect();
            if more > 0 {
                names.push(format!("and {more} more"));
            }
            self.warnings.push(format!(
                "the copy of font \"{family}\" kept in this file lacks letters added since; \
                 using Noto Sans for: {}. Open and save the report on a PC that has \
                 the font to put them in",
                names.join(" ")
            ));
        }
    }
}
