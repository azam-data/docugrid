//! Lists in the Word copy: Word's own numbering, marked as on the pages.

use std::fmt::Write as _;

use docugrid_ast::{Block, Counting, ListItem, ListLook, Marker, Signs};
use docugrid_typeset::compile::marker_look;

use crate::{Own, Writer, esc};

/// How far the text of an item stands in from its number or bullet, in
/// twips.
const HANGING: i64 = 360;
/// The room that each further number of `1.1.1` takes, in twips.
const NUMBER_ROOM: i64 = 180;
/// The levels a list has in Word.
const LEVELS: usize = 9;

/// A list as Word numbers it (its `w:num`).
#[derive(Clone, PartialEq)]
pub(crate) struct WordList {
    levels: [Marker; LEVELS],
    /// The first item's number.
    start: u32,
    /// The run properties of its numbers and bullets.
    words: String,
}

impl WordList {
    fn new(ordered: bool, look: &ListLook, start: u32, words: String) -> Self {
        Self {
            levels: std::array::from_fn(|level| look.marker(ordered, level)),
            start,
            words,
        }
    }

    fn looks_as(&self, other: &Self) -> bool {
        (&self.levels, &self.words) == (&other.levels, &other.words)
    }

    /// The levels whose numbers stand in the marker of `level`.
    fn numbers_in(&self, level: usize) -> Vec<usize> {
        match self.levels[level] {
            Marker::Bullet(_) => Vec::new(),
            Marker::Number(..) => vec![level],
            Marker::Outline => (0..=level)
                .filter(|l| self.levels[*l].is_number())
                .collect(),
        }
    }

    /// The room between a marker at `level` and the text.
    fn hanging(&self, level: usize) -> i64 {
        let more = self.numbers_in(level).len().saturating_sub(1);
        HANGING + NUMBER_ROOM * i64::try_from(more).unwrap_or(0)
    }

    /// Where the text of the items at `level` starts, in twips.
    fn left(&self, level: usize) -> i64 {
        (0..=level).map(|l| self.hanging(l)).sum()
    }

    /// The level as Word's `w:lvl`.
    fn level_xml(&self, level: usize) -> String {
        let (format, text) = match self.levels[level] {
            Marker::Bullet(c) => ("bullet", c.to_string()),
            Marker::Outline => {
                let numbers = self.numbers_in(level).into_iter();
                let numbers: Vec<_> = numbers.map(|l| format!("%{}", l + 1)).collect();
                ("decimal", numbers.join("."))
            }
            Marker::Number(counting, signs) => {
                let format = match counting {
                    Counting::Numbers => "decimal",
                    Counting::SmallLetters => "lowerLetter",
                    Counting::Capitals => "upperLetter",
                    Counting::SmallRoman => "lowerRoman",
                    Counting::Roman => "upperRoman",
                };
                let n = level + 1;
                let text = match signs {
                    Signs::Dot => format!("%{n}."),
                    Signs::Bracket => format!("%{n})"),
                    Signs::Brackets => format!("(%{n})"),
                };
                (format, text)
            }
        };
        // The numbers above count as 1, 2, 3 here, whatever they are there.
        let plain = match self.levels[level] {
            Marker::Outline => "<w:isLgl/>",
            _ => "",
        };
        let words = match self.words.as_str() {
            "" => String::new(),
            words => format!("<w:rPr>{words}</w:rPr>"),
        };
        format!(
            "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/>{plain}<w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"{}\"/></w:pPr>{words}</w:lvl>",
            esc(&text),
            self.left(level),
            self.hanging(level)
        )
    }
}

/// `word/numbering.xml`: each look once, and the lists that have it.
pub(crate) fn numbering(lists: &[WordList]) -> String {
    let mut s = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    );
    let mut looks: Vec<&WordList> = Vec::new();
    let mut nums = String::new();
    for (n, list) in lists.iter().enumerate() {
        let look = looks
            .iter()
            .position(|l| l.looks_as(list))
            .unwrap_or_else(|| {
                looks.push(list);
                looks.len() - 1
            });
        let _ = write!(
            nums,
            "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"{}\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"{}\"/></w:lvlOverride></w:num>",
            n + 1,
            look + 1,
            list.start
        );
    }
    for (n, look) in looks.iter().enumerate() {
        let _ = write!(
            s,
            "<w:abstractNum w:abstractNumId=\"{}\"><w:multiLevelType w:val=\"hybridMultilevel\"/>",
            n + 1
        );
        for level in 0..LEVELS {
            s.push_str(&look.level_xml(level));
        }
        s.push_str("</w:abstractNum>");
    }
    s.push_str(&nums);
    s.push_str("</w:numbering>");
    s
}

impl Writer<'_> {
    /// The number in Word (`w:numId`) of the list `block`. One that goes on
    /// from a list which looks the same is the same list to Word, so its
    /// numbers follow when that one grows.
    pub(crate) fn list_number(&mut self, block: &Block, ordered: bool, look: &ListLook) -> usize {
        let style = block.style_text(&self.input.theme.styles).map(marker_look);
        let words = style.map_or_else(String::new, |style| {
            // Written out, not as the paragraph's words are.
            let paragraph = std::mem::take(&mut self.paragraph);
            let words = self.run_props("", &style, None);
            self.paragraph = paragraph;
            words
        });
        let start = self.list_starts.get(block.id.as_str());
        let list = WordList::new(ordered, look, start.copied().unwrap_or(1), words);
        if look.continues
            && let Some(above) = self
                .lists
                .iter()
                .skip(self.lists_before)
                .rposition(|l| l.levels[0] == list.levels[0])
                .map(|n| n + self.lists_before)
            && self.lists[above].looks_as(&list)
        {
            return above + 1;
        }
        self.lists.push(list);
        self.lists.len()
    }

    /// The items of list `num` (see [`Self::list_number`]); `last` says that
    /// nothing of the list comes after them. `was` is the list and its
    /// number before its look was changed.
    pub(crate) fn list(
        &mut self,
        items: &[ListItem],
        num: usize,
        level: usize,
        last: bool,
        (block, was): (&Block, Option<&(Block, usize)>),
        out: &mut String,
    ) {
        for (i, item) in items.iter().enumerate() {
            let first = level == 0 && out.is_empty();
            let (bs, be) = if first {
                self.bookmark(&block.id)
            } else {
                (String::new(), String::new())
            };
            let body = self.inlines(&item.inlines, block.lang);
            let level = level.min(LEVELS - 1);
            let last = last && i + 1 == items.len();
            let props = |block: &Block, num: usize| {
                let list = &self.lists[num - 1];
                let own = Own {
                    first,
                    last: last && item.children.is_empty(),
                    left: list.left(level),
                    right: 0,
                    hanging: list.hanging(level),
                };
                let number = format!(
                    "<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{num}\"/></w:numPr>"
                );
                let layout = self.layout_props(block, own);
                Self::para_props(Some("ListParagraph"), block, Some(own), &number, &layout)
            };
            let before = was.map(|(b, num)| props(b, *num));
            let props = self.p_pr(&props(block, num), block, before.as_deref(), &item.track);
            let _ = write!(out, "<w:p>{props}{bs}{body}{be}</w:p>");
            self.list(&item.children, num, level + 1, last, (block, was), out);
        }
    }
}
