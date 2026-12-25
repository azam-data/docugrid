//! Comparing two texts word by word (Phase WP): what stayed, what was taken
//! out and what was put in, in reading order.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// Most cells of the table that finds what two lists have in common; more
/// is compared by lines, then not at all.
const MAX_CELLS: usize = 16_000_000;

/// What happened to a stretch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    Same,
    Removed,
    Added,
}

/// What `new` did to `old`: stretches in order, `Same` and `Removed` as
/// ranges of `old`, `Added` as ranges of `new`. Between two that stayed,
/// what was removed comes before what was added.
///
/// `None` when both are too long to compare.
#[must_use]
pub fn compare_lists<T: PartialEq>(old: &[T], new: &[T]) -> Option<Vec<(Fate, Range<usize>)>> {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let (o, n) = (&old[start..], &new[start..]);
    let end = o
        .iter()
        .rev()
        .zip(n.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (o, n) = (&o[..o.len() - end], &n[..n.len() - end]);
    let width = n.len() + 1;
    let cells = (o.len() + 1)
        .checked_mul(width)
        .filter(|c| *c <= MAX_CELLS)?;
    // common[i][j]: the most that o[i..] and n[j..] have in common.
    let mut common = vec![0u32; cells];
    for i in (0..o.len()).rev() {
        for j in (0..n.len()).rev() {
            let at = i * width + j;
            common[at] = if o[i] == n[j] {
                common[at + width + 1] + 1
            } else {
                common[at + width].max(common[at + 1])
            };
        }
    }
    let mut out = Vec::new();
    let mut push = |fate, range: Range<usize>| {
        if !range.is_empty() {
            out.push((fate, range));
        }
    };
    let (mut i, mut j) = (0, 0);
    let mut same = 0..start;
    loop {
        // What changed before the next that both have.
        let (from_i, from_j) = (i, j);
        while i < o.len() && j < n.len() && o[i] != n[j] {
            if common[(i + 1) * width + j] >= common[i * width + j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
        if i == o.len() || j == n.len() {
            (i, j) = (o.len(), n.len());
        }
        if i > from_i || j > from_j {
            push(Fate::Same, same.clone());
            push(Fate::Removed, start + from_i..start + i);
            push(Fate::Added, start + from_j..start + j);
            same = start + i..start + i;
        }
        if i == o.len() {
            break;
        }
        i += 1;
        j += 1;
        same.end += 1;
    }
    same.end += end;
    push(Fate::Same, same);
    Some(out)
}

/// The words that changed between two texts. A space alone between two
/// changed words counts as changed with them, so that a new phrase reads as
/// one.
#[must_use]
pub fn compare_texts(old: &str, new: &str) -> Vec<(Fate, String)> {
    let words = |t| UnicodeSegmentation::split_word_bounds(t).collect::<Vec<&str>>();
    let lines = |t: &str| {
        t.split_inclusive('\n')
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (a, b) = (words(old), words(new));
    if let Some(steps) = compare_lists(&a, &b) {
        return joined(steps, &a, &b);
    }
    let (a, b) = (lines(old), lines(new));
    match compare_lists(&a, &b) {
        Some(steps) => joined(steps, &a, &b),
        None => vec![
            (Fate::Removed, old.to_owned()),
            (Fate::Added, new.to_owned()),
        ],
    }
}

fn joined<T: AsRef<str>>(
    steps: Vec<(Fate, Range<usize>)>,
    old: &[T],
    new: &[T],
) -> Vec<(Fate, String)> {
    let text = |list: &[T]| list.iter().map(AsRef::as_ref).collect::<String>();
    let last = steps.len().saturating_sub(1);
    let mut out: Vec<(Fate, String)> = Vec::new();
    let (mut removed, mut added) = (String::new(), String::new());
    for (at, (fate, range)) in steps.into_iter().enumerate() {
        match fate {
            Fate::Removed => removed.push_str(&text(&old[range])),
            Fate::Added => added.push_str(&text(&new[range])),
            Fate::Same => {
                let same = text(&old[range]);
                if at > 0 && at < last && same == " " && !(removed.is_empty() || added.is_empty()) {
                    removed.push(' ');
                    added.push(' ');
                    continue;
                }
                flush(&mut out, &mut removed, &mut added);
                out.push((Fate::Same, same));
            }
        }
    }
    flush(&mut out, &mut removed, &mut added);
    out
}

fn flush(out: &mut Vec<(Fate, String)>, removed: &mut String, added: &mut String) {
    for (fate, text) in [(Fate::Removed, removed), (Fate::Added, added)] {
        if !text.is_empty() {
            out.push((fate, std::mem::take(text)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `[-taken out-]`, `{+put in+}`.
    fn marked(old: &str, new: &str) -> String {
        let steps = compare_texts(old, new);
        let side = |not| {
            let kept = steps.iter().filter(|(f, _)| *f != not);
            kept.map(|(_, t)| t.as_str()).collect::<String>()
        };
        assert_eq!(
            (side(Fate::Added), side(Fate::Removed)),
            (old.into(), new.into())
        );
        let show = |(fate, text): &(Fate, String)| match fate {
            Fate::Same => text.clone(),
            Fate::Removed => format!("[-{text}-]"),
            Fate::Added => format!("{{+{text}+}}"),
        };
        steps.iter().map(show).collect()
    }

    #[test]
    fn changed_words_are_marked() {
        assert_eq!(marked("", ""), "");
        assert_eq!(marked("same words", "same words"), "same words");
        assert_eq!(marked("", "new"), "{+new+}");
        assert_eq!(
            marked(
                "The LCR was 112% in June.",
                "The LCR was 118% in June 2026."
            ),
            "The LCR was [-112-]{+118+}% in June{+ 2026+}."
        );
        // A phrase replaced reads as one.
        assert_eq!(
            marked("We expect a slow year.", "We see no growth year."),
            "We [-expect a slow-]{+see no growth+} year."
        );
        assert_eq!(
            marked("ব্যাংকের তারল্য ভালো", "ব্যাংকের মূলধন ভালো"),
            "ব্যাংকের [-তারল্য-]{+মূলধন+} ভালো"
        );
    }

    #[test]
    fn long_texts_are_compared_by_lines() {
        let text = |n: usize| {
            let line = |i| {
                format!(
                    "row {i} of the {} table\n",
                    if i == n { "new" } else { "old" }
                )
            };
            (0..3000).map(line).collect::<String>()
        };
        let steps = compare_texts(&text(5), &text(2990));
        let changed = steps.iter().filter(|(f, _)| *f != Fate::Same).count();
        assert_eq!(changed, 4);
    }
}
