//! The index (Phase 11): the terms marked in the text (`marks.index`), in
//! order of the alphabet, with the places each is marked at. The layout
//! turns the places into page numbers.

use std::collections::BTreeMap;

use crate::model::{Block, BlockContent, BlockId, Document, IndexTerm, Inline, ListItem};

/// Where a term is marked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexPlace {
    pub block: BlockId,
    /// Which list item, which inline (inside a footnote, the footnote's
    /// and then the one in it). `None` in a heading or a caption: those are
    /// shown again in the contents lists, so the block itself is the place.
    pub inline: Option<(Vec<usize>, Vec<usize>)>,
}

impl IndexPlace {
    /// The place's name in the layout: the block's id, or a name no block
    /// can have, such as `dgix:b12:0.3:5` (item, then inline).
    #[must_use]
    pub fn label(&self) -> String {
        let path = |p: &[usize]| {
            let parts: Vec<String> = p.iter().map(ToString::to_string).collect();
            parts.join(".")
        };
        match &self.inline {
            None => self.block.to_string(),
            Some((item, inline)) if item.is_empty() => {
                format!("dgix:{}:{}", self.block, path(inline))
            }
            Some((item, inline)) => format!("dgix:{}:{}:{}", self.block, path(item), path(inline)),
        }
    }
}

/// One term of the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexItem {
    /// As first written in the report ("liquidity" and "Liquidity" are one
    /// term).
    pub term: String,
    /// Where the term itself is marked, in reading order.
    pub places: Vec<IndexPlace>,
    /// The terms under it, with none under them.
    pub subs: Vec<IndexItem>,
}

impl IndexItem {
    /// What the term is sorted by; its first letter starts a group.
    #[must_use]
    pub fn letter(&self) -> Option<char> {
        key(&self.term).chars().next()
    }
}

/// The index term that starts at inline `n`, if any. Words marked with one
/// term that are in pieces (some of them bold, say) are marked once.
#[must_use]
pub fn index_mark_at<'a>(inlines: &'a [Inline], n: usize) -> Option<&'a IndexTerm> {
    let term = |i: &'a Inline| match i {
        Inline::Text { marks, .. } if !i.is_deleted() => marks.index.as_ref(),
        _ => None,
    };
    let index = term(inlines.get(n)?)?;
    let before = n.checked_sub(1).and_then(|p| term(&inlines[p]));
    (before != Some(index)).then_some(index)
}

/// Every term marked in the report, in order of the alphabet.
#[must_use]
pub fn index_items(doc: &Document) -> Vec<IndexItem> {
    type Sorted = BTreeMap<String, (IndexItem, BTreeMap<String, IndexItem>)>;
    let new = |term: &str| IndexItem {
        term: tidy(term),
        places: Vec::new(),
        subs: Vec::new(),
    };
    let mut found: Sorted = BTreeMap::new();
    for block in doc.sections.iter().flat_map(|s| &s.blocks) {
        for_each_mark(block, &mut |index, place| {
            let (item, subs) = found
                .entry(key(&index.term))
                .or_insert_with(|| (new(&index.term), BTreeMap::new()));
            match &index.sub {
                None => item.places.push(place),
                Some(sub) => {
                    let sub = subs.entry(key(sub)).or_insert_with(|| new(sub));
                    sub.places.push(place);
                }
            }
        });
    }
    found
        .into_values()
        .map(|(mut item, subs)| {
            item.subs = subs.into_values().collect();
            item
        })
        .collect()
}

/// Single spaces, none at the ends.
fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What terms are compared and sorted by: small letters, from the first
/// letter or digit on.
fn key(s: &str) -> String {
    let t = tidy(s).to_lowercase();
    let from = t.find(char::is_alphanumeric).unwrap_or(0);
    t[from..].to_string()
}

fn for_each_mark(block: &Block, f: &mut dyn FnMut(&IndexTerm, IndexPlace)) {
    struct Walk<'a> {
        block: &'a Block,
        whole: bool,
        item: Vec<usize>,
        inline: Vec<usize>,
    }
    fn inlines(w: &mut Walk<'_>, list: &[Inline], f: &mut dyn FnMut(&IndexTerm, IndexPlace)) {
        for (n, i) in list.iter().enumerate() {
            w.inline.push(n);
            if let Some(index) = index_mark_at(list, n) {
                let inline = (!w.whole).then(|| (w.item.clone(), w.inline.clone()));
                let block = w.block.id.clone();
                f(index, IndexPlace { block, inline });
            } else if let Inline::Footnote { inlines: inner, .. } = i {
                inlines(w, inner, f);
            }
            w.inline.pop();
        }
    }
    fn items(w: &mut Walk<'_>, list: &[ListItem], f: &mut dyn FnMut(&IndexTerm, IndexPlace)) {
        for (n, it) in list.iter().enumerate() {
            w.item.push(n);
            inlines(w, &it.inlines, f);
            items(w, &it.children, f);
            w.item.pop();
        }
    }
    let mut w = Walk {
        block,
        whole: !matches!(
            block.content,
            BlockContent::Paragraph { .. } | BlockContent::List { .. }
        ),
        item: Vec::new(),
        inline: Vec::new(),
    };
    match &block.content {
        BlockContent::Paragraph { inlines: l, .. } | BlockContent::Heading { inlines: l, .. } => {
            inlines(&mut w, l, f);
        }
        BlockContent::List { items: l, .. } => items(&mut w, l, f),
        BlockContent::Table { caption, .. }
        | BlockContent::Chart { caption, .. }
        | BlockContent::Image { caption, .. } => inlines(&mut w, caption, f),
        BlockContent::Equation { .. }
        | BlockContent::Bibliography { .. }
        | BlockContent::Index
        | BlockContent::Contents { .. }
        | BlockContent::PageBreak
        | BlockContent::ColumnBreak => {}
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn terms_are_sorted_grouped_and_marked_once() {
        let doc = serde_json::json!({"schema_version": 1, "title": "T", "sections": [
        {"id": "s1", "master_page": "report-body", "blocks": [
            {"id": "h1", "content": {"type": "heading", "level": 1, "inlines": [
                {"type": "text", "text": "Liquidity", "marks": {"index": {"term": "Liquidity"}}}]}},
            {"id": "b1", "content": {"type": "paragraph", "inlines": [
                {"type": "text", "text": "The "},
                {"type": "text", "text": "coverage ", "marks": {"index": {"term": "liquidity", "sub": "coverage ratio"}}},
                {"type": "text", "text": "ratio", "marks": {"bold": true, "index": {"term": "liquidity", "sub": "coverage ratio"}}},
                {"type": "footnote", "inlines": [
                    {"type": "text", "text": "“ALCO”", "marks": {"index": {"term": "“ALCO”"}}}]}]}},
            {"id": "l1", "content": {"type": "list", "ordered": false, "items": [
                {"inlines": [{"type": "text", "text": "x"}], "children": [
                    {"inlines": [{"type": "text", "text": "liquidity ", "marks": {"index": {"term": " liquidity "}}}]}]}]}},
            {"id": "ix", "content": {"type": "index"}}
        ]}]});
        let doc = Document::from_json(&serde_json::to_vec(&doc).unwrap()).unwrap();
        let items = index_items(&doc);
        let terms: Vec<_> = items.iter().map(|i| i.term.as_str()).collect();
        assert_eq!(terms, ["“ALCO”", "Liquidity"]);
        assert_eq!(items[0].letter(), Some('a'));
        let labels = |i: &IndexItem| i.places.iter().map(IndexPlace::label).collect::<Vec<_>>();
        assert_eq!(labels(&items[0]), ["dgix:b1:3.0"]);
        assert_eq!(labels(&items[1]), ["h1", "dgix:l1:0.0:0"]);
        assert_eq!(items[1].subs[0].term, "coverage ratio");
        assert_eq!(
            labels(&items[1].subs[0]),
            ["dgix:b1:1"],
            "in two pieces, marked once"
        );
    }

    #[test]
    fn a_term_has_letters_and_a_limit() {
        for (term, ok) in [
            ("Basel III", true),
            ("  ", false),
            (&*"x".repeat(101), false),
        ] {
            let doc = serde_json::json!({"schema_version": 1, "title": "T", "sections": [
                {"id": "s1", "master_page": "report-body", "blocks": [
                    {"id": "b1", "content": {"type": "paragraph", "inlines": [
                        {"type": "text", "text": "x", "marks": {"index": {"term": term}}}]}}]}]});
            let read = Document::from_json(&serde_json::to_vec(&doc).unwrap());
            assert_eq!(read.is_ok(), ok, "{term:?}");
        }
    }
}
