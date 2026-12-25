//! Each section of the live markup in a file of its own (Phase 8 part 2).
//!
//! Typst reads (evaluates) a file's markup again whenever its text
//! changes, and before this part the whole report was one file: every key
//! read the markup of all 108 pages again (about 6 to 14 ms). Typst keeps
//! what it read from each file it includes, so the live layout now gives
//! it the report as one file per section:
//!
//! * `main.typ`: the prologue (settings, show rules and helpers), then one
//!   `#include` line per section, so the settings apply to every section
//!   as before;
//! * `dg-live-prologue.typ`: the prologue again, which each section imports
//!   for the helpers it calls (an included file sees nothing of the file
//!   that includes it);
//! * `dg-live-section-N.typ`: that import line, then section N's markup.
//!
//! A key changes one section's file, so only that file is read again. The
//! main file and the prologue do not change while typing, and Typst reuses
//! what it read from them. The files sit next to `main.typ`, so paths in a
//! section (`assets/…`, `charts/…`) mean what they meant in the one file.
//!
//! Since Phase 8 part 3 each section is also laid out as a piece of its own
//! (see `warm.rs`), so it has a root file too:
//!
//! * `dg-live-root-N.typ`: the prologue, then the one `#include` line of
//!   section N, so the settings apply to it as they do in `main.typ`.
//!
//! Places in the markup ([`crate::textmap::TextMap`] offsets and a
//! [`super::Hit`]'s range) stay offsets in the one markup string the
//! compile made; [`Parts::markup_range`] turns a range in a part back into
//! one.

use std::ops::Range;

use typst::syntax::FileId;

use crate::world::{MAIN_FILE, file_id};

/// The prologue as a file of its own.
const PROLOGUE: &str = "dg-live-prologue.typ";
/// The line each section's file starts with.
const IMPORT: &str = "#import \"dg-live-prologue.typ\": *\n";

/// One file of the split markup.
#[derive(Debug, Clone)]
struct Part {
    id: FileId,
    /// Where the file's own markup (after its import line) starts in the
    /// one markup string.
    base: usize,
    /// Where it ends there.
    end: usize,
    /// Bytes before the file's own markup (the import line).
    header: usize,
    /// Whether the file holds only a copy of the prologue's text (the
    /// imported prologue, a section's root file): no run of the document
    /// starts there.
    copy: bool,
}

/// How the live markup is split into files, for mapping places back.
#[derive(Debug, Clone, Default)]
pub(super) struct Parts {
    /// The files holding the markup's text, in markup order. One part (the
    /// main file, all of it) when the markup is not split.
    parts: Vec<Part>,
    /// The files laid out, one per piece, in page order: the main file when
    /// the markup is not split, else each section's root file.
    roots: Vec<Root>,
}

/// A file laid out as a piece.
#[derive(Debug, Clone, Copy)]
pub(super) struct Root {
    pub id: FileId,
    /// Its pages have margins that mirror, so it matters whether the piece
    /// starts on an odd or an even page.
    pub facing: bool,
}

impl Root {
    fn new(path: &str, markup: &str) -> Self {
        // Typst's name for the margin at the bound edge, in the first line
        // of a section, its `#set page`.
        let facing = markup
            .lines()
            .next()
            .is_some_and(|l| l.contains("inside: "));
        Self {
            id: id(path),
            facing,
        }
    }
}

/// The files to give the world for one update.
pub(super) struct Files {
    pub main: String,
    /// Path and markup of each file the main file reaches.
    pub parts: Vec<(String, String)>,
    pub map: Parts,
}

/// Splits `markup` at `starts` (where each section starts; the first one
/// ends the prologue). The markup stays one file when `starts` is empty or
/// does not fit it (offsets out of order, past its end or inside a
/// letter).
pub(super) fn split(markup: &str, starts: &[usize]) -> Files {
    let fits = !starts.is_empty()
        && starts.windows(2).all(|w| w[0] < w[1])
        && starts
            .iter()
            .all(|&s| s < markup.len() && markup.is_char_boundary(s));
    if !fits {
        return Files {
            main: markup.to_owned(),
            parts: Vec::new(),
            map: Parts {
                parts: vec![Part {
                    id: id(MAIN_FILE),
                    base: 0,
                    end: markup.len(),
                    header: 0,
                    copy: false,
                }],
                // The one piece starts on page 1.
                roots: vec![Root {
                    id: id(MAIN_FILE),
                    facing: false,
                }],
            },
        };
    }
    let prologue = &markup[..starts[0]];
    let mut main = String::with_capacity(prologue.len() + 40 * starts.len());
    main.push_str(prologue);
    let mut parts = Vec::with_capacity(2 * starts.len() + 1);
    let mut map = Vec::with_capacity(2 * starts.len() + 2);
    let mut roots = Vec::with_capacity(starts.len());
    // Text the prologue's own lines lay out (none of the document's runs)
    // keeps its place: in the main file, in a section's root file, or in
    // the imported copy when a helper made it.
    let prologue_part = |path: &str, copy: bool| Part {
        id: id(path),
        base: 0,
        end: prologue.len(),
        header: 0,
        copy,
    };
    map.push(prologue_part(MAIN_FILE, false));
    map.push(prologue_part(PROLOGUE, true));
    parts.push((PROLOGUE.to_owned(), prologue.to_owned()));
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(markup.len());
        let path = format!("dg-live-section-{n}.typ");
        let include = format!("#include \"{path}\"\n");
        main.push_str(&include);
        let root = format!("dg-live-root-{n}.typ");
        map.push(prologue_part(&root, true));
        roots.push(Root::new(&root, &markup[start..end]));
        parts.push((root, format!("{prologue}{include}")));
        let mut text = String::with_capacity(IMPORT.len() + end - start);
        text.push_str(IMPORT);
        text.push_str(&markup[start..end]);
        map.push(Part {
            id: id(&path),
            base: start,
            end,
            header: IMPORT.len(),
            copy: false,
        });
        parts.push((path, text));
    }
    Files {
        main,
        parts,
        map: Parts { parts: map, roots },
    }
}

fn id(path: &str) -> FileId {
    file_id(path).expect("live file paths are valid")
}

impl Parts {
    /// `range` in the file `id` as a range in the one markup string.
    pub(super) fn markup_range(&self, id: FileId, range: Range<usize>) -> Option<Range<usize>> {
        let part = self.parts.iter().find(|p| p.id == id)?;
        let start = part.base + range.start.checked_sub(part.header)?;
        let end = part.base + range.end.checked_sub(part.header)?;
        (end <= part.end).then_some(start..end)
    }

    /// Each file holding text of the markup, with the stretch of the one
    /// markup string it holds and how many bytes precede that stretch in
    /// the file. Copies of the prologue are left out (they hold the same
    /// text as the main file's start).
    pub(super) fn files(&self) -> impl Iterator<Item = (FileId, Range<usize>, usize)> + '_ {
        self.parts
            .iter()
            .filter(|p| !p.copy)
            .map(|p| (p.id, p.base..p.end, p.header))
    }

    /// The files to lay out, one per piece, in page order.
    pub(super) fn roots(&self) -> &[Root] {
        &self.roots
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root_ids(files: &Files) -> Vec<FileId> {
        files.map.roots().iter().map(|r| r.id).collect()
    }

    #[test]
    fn sections_go_in_files_of_their_own_and_places_map_back() {
        let markup = "#let a = 1\n#set page(width: 1cm)\nA\n#set page(width: 2cm)\nB\n";
        let s1 = markup.find("#set").expect("in the test markup");
        let s2 = markup.rfind("#set").expect("in the test markup");
        let files = split(markup, &[s1, s2]);
        assert_eq!(
            files.main,
            "#let a = 1\n#include \"dg-live-section-0.typ\"\n#include \"dg-live-section-1.typ\"\n"
        );
        assert_eq!(files.parts.len(), 5);
        assert_eq!(
            files.parts[0],
            (PROLOGUE.to_owned(), "#let a = 1\n".to_owned())
        );
        // Each section is laid out from a root file of its own: the
        // prologue, then its one include line.
        assert_eq!(
            files.parts[3],
            (
                "dg-live-root-1.typ".to_owned(),
                "#let a = 1\n#include \"dg-live-section-1.typ\"\n".to_owned()
            )
        );
        assert_eq!(
            root_ids(&files),
            &[id("dg-live-root-0.typ"), id("dg-live-root-1.typ")]
        );
        assert_eq!(
            files.parts[4].1,
            format!("{IMPORT}#set page(width: 2cm)\nB\n")
        );
        // "B" in section 1's file is "B" in the markup.
        let b = files.parts[4].1.find('B').expect("in the test markup");
        let back = files
            .map
            .markup_range(id("dg-live-section-1.typ"), b..b + 1)
            .expect("in the test markup");
        assert_eq!(&markup[back], "B");
        // The import line has no place in the markup.
        assert!(
            files
                .map
                .markup_range(id("dg-live-section-1.typ"), 0..1)
                .is_none()
        );
        let files_in_order: Vec<_> = files.map.files().map(|f| f.1).collect();
        assert_eq!(files_in_order, vec![0..s1, s1..s2, s2..markup.len()]);
    }

    #[test]
    fn markup_that_does_not_fit_the_starts_stays_one_file() {
        let markup = "#set page(width: 1cm)\nA\n";
        for starts in [&[][..], &[5, 3], &[40], &[3, 3]] {
            let files = split(markup, starts);
            assert_eq!(files.main, markup);
            assert!(files.parts.is_empty());
            assert_eq!(files.map.markup_range(id(MAIN_FILE), 2..4), Some(2..4));
            assert_eq!(root_ids(&files), &[id(MAIN_FILE)]);
        }
    }
}
