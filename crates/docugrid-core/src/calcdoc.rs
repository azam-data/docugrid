//! Calc names as the document uses them: Data Pills, `{{pill}}`s in
//! equations, and table blocks. Used for the impact check before a rename or
//! delete, and to carry a rename into the document.

use docugrid_ast::{Block, BlockContent, Document, Inline, ListItem, SavedText, Sparkline};
use docugrid_calc::{CalcError, CalcWorkbook};

/// Adds a sheet for a table to stand on by itself, named after it (with a
/// number when a sheet has that name). Answers the sheet's name.
pub(crate) fn add_table_sheet(calc: &mut CalcWorkbook, table: &str) -> Result<String, CalcError> {
    let mut sheet: String = table.chars().take(31).collect();
    let mut n = 2;
    while calc
        .sheet_names()
        .iter()
        .any(|s| s.eq_ignore_ascii_case(&sheet))
    {
        sheet = format!("{}{n}", table.chars().take(28).collect::<String>());
        n += 1;
    }
    calc.add_sheet(&sheet)?;
    Ok(sheet)
}

/// The blocks of a document's text and of its standard texts.
pub(crate) fn document_blocks(document: &mut Document) -> impl Iterator<Item = &mut Block> {
    let texts = document.saved_texts.iter_mut().flat_map(|t| &mut t.blocks);
    let sections = document.sections.iter_mut().flat_map(|s| &mut s.blocks);
    sections.chain(texts)
}

/// Every reference a block uses: Data Pills and `{{...}}` in equations.
pub(crate) fn block_refs(b: &Block) -> Vec<String> {
    let mut out = Vec::new();
    let mut f = |r: &str| {
        out.push(r.trim().to_owned());
        r.to_owned()
    };
    let _ = map_content(&b.content, &mut f);
    out
}

/// The table a table block shows, if it is one.
pub(crate) fn block_table(b: &Block) -> Option<&str> {
    match &b.content {
        BlockContent::Table { table, .. } => Some(table),
        _ => None,
    }
}

/// A copy of the block with every reference passed through `f` and the
/// table block's table renamed by `table`; `None` when nothing changed.
pub(crate) fn rename_block(
    b: &Block,
    f: &mut dyn FnMut(&str) -> String,
    table: &dyn Fn(&str) -> Option<String>,
) -> Option<Block> {
    let mut content = map_content(&b.content, f);
    if let BlockContent::Table { table: t, .. } = &mut content
        && let Some(n) = table(t)
    {
        *t = n;
    }
    (content != b.content).then(|| Block {
        content,
        ..b.clone()
    })
}

/// A saved text with `renamed` done to its blocks; `None` when nothing
/// changed.
pub(crate) fn rename_saved_text(
    t: &SavedText,
    renamed: impl Fn(&Block) -> Option<Block>,
) -> Option<SavedText> {
    let mut out = t.clone();
    let mut changed = false;
    for b in &mut out.blocks {
        if let Some(next) = renamed(b) {
            *b = next;
            changed = true;
        }
    }
    changed.then_some(out)
}

fn map_latex(s: &str, f: &mut dyn FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else { break };
        out.push_str(&rest[..start + 2]);
        let inner = &after[..end];
        let next = if inner.trim().is_empty() {
            inner.to_owned()
        } else {
            f(inner.trim())
        };
        out.push_str(if next == inner.trim() { inner } else { &next });
        out.push_str("}}");
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

fn map_inlines(list: &[Inline], f: &mut dyn FnMut(&str) -> String) -> Vec<Inline> {
    list.iter()
        .map(|i| match i {
            Inline::DataPill { reference, track } => {
                let next = f(reference.trim());
                Inline::DataPill {
                    reference: if next == reference.trim() {
                        reference.clone()
                    } else {
                        next
                    },
                    track: track.clone(),
                }
            }
            Inline::Sparkline(s) => Inline::Sparkline(Sparkline {
                reference: f(s.reference.trim()),
                ..s.clone()
            }),
            Inline::Math { latex, track } => Inline::Math {
                latex: map_latex(latex, f),
                track: track.clone(),
            },
            Inline::Footnote {
                inlines,
                endnote,
                track,
            } => Inline::Footnote {
                inlines: map_inlines(inlines, f),
                endnote: *endnote,
                track: track.clone(),
            },
            other => other.clone(),
        })
        .collect()
}

fn map_items(list: &[ListItem], f: &mut dyn FnMut(&str) -> String) -> Vec<ListItem> {
    list.iter()
        .map(|it| ListItem {
            inlines: map_inlines(&it.inlines, f),
            children: map_items(&it.children, f),
            track: it.track.clone(),
        })
        .collect()
}

fn map_content(c: &BlockContent, f: &mut dyn FnMut(&str) -> String) -> BlockContent {
    let mut c = c.clone();
    match &mut c {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
            *inlines = map_inlines(inlines, f);
        }
        BlockContent::List { items, .. } => *items = map_items(items, f),
        BlockContent::Table { caption, .. }
        | BlockContent::Chart { caption, .. }
        | BlockContent::Image { caption, .. } => *caption = map_inlines(caption, f),
        BlockContent::Equation { latex } => *latex = map_latex(latex, f),
        BlockContent::PageBreak
        | BlockContent::ColumnBreak
        | BlockContent::Bibliography { .. }
        | BlockContent::Index
        | BlockContent::Contents { .. } => {}
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latex_pills_are_mapped() {
        let mut f = |r: &str| r.replace("Loans", "Credit");
        assert_eq!(
            map_latex(r"\frac{ {{Loans[A]}} }{2} + {{ }}", &mut f),
            r"\frac{ {{Credit[A]}} }{2} + {{ }}"
        );
    }
}
