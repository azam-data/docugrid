//! Word writes a list as paragraphs that name their level
//! (`mso-list:l0 level2 lfo1`), each with its number or bullet as text. This
//! turns them into lists before the copy is read.

use super::html::{Child, Element, Tree};

/// The level that a paragraph of a list names.
fn level(e: &Element) -> Option<u32> {
    if e.tag != "p" {
        return None;
    }
    let style = e.attr("style")?.to_ascii_lowercase();
    let after = style.split_once("mso-list:")?.1.trim_start();
    let mut words = after.strip_prefix('l')?.split_ascii_whitespace();
    let list = words.next()?;
    if list.is_empty() || !list.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    words
        .next()?
        .strip_prefix("level")?
        .chars()
        .next()?
        .to_digit(10)
}

/// Whether `mark` is a number or letter with a full stop or a bracket.
fn is_number(mark: &str) -> bool {
    let mark = mark.trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}');
    let mark = mark.strip_prefix('(').unwrap_or(mark);
    let end = mark.find(['.', ')']).unwrap_or(0);
    let counts = |c: char| c.is_ascii_alphanumeric() || ('\u{9e6}'..='\u{9ef}').contains(&c);
    (1..=5).contains(&mark[..end].chars().count()) && mark[..end].chars().all(counts)
}

pub(super) fn make_lists(tree: &mut Tree) {
    // Lists made here are at the end, and hold no such paragraphs.
    for parent in 0..tree.elements.len() {
        let inside = tree.inside(parent);
        if inside.iter().any(|e| level(&tree.elements[*e]).is_some()) {
            join(tree, parent);
        }
    }
}

/// Makes the paragraphs of lists right in `parent` into lists.
fn join(tree: &mut Tree, parent: usize) {
    let children = std::mem::take(&mut tree.elements[parent].children);
    let mut out: Vec<Child> = Vec::with_capacity(children.len());
    // The lists that are open, by level, from the outside in.
    let mut open: Vec<(u32, usize)> = Vec::new();
    for child in children {
        let p = match &child {
            Child::Text(t) if !open.is_empty() && t.trim().is_empty() => continue,
            Child::Element(e) => level(&tree.elements[*e]).map(|level| (*e, level)),
            Child::Text(_) => None,
        };
        let Some((p, level)) = p else {
            open.clear();
            out.push(child);
            continue;
        };
        let mark = take_mark(tree, p).unwrap_or_default();
        let tag = if is_number(&mark) { "ol" } else { "ul" };
        while open
            .last()
            .is_some_and(|(l, list)| *l > level || (*l == level && tree.elements[*list].tag != tag))
        {
            open.pop();
        }
        if open.last().is_none_or(|(l, _)| *l < level) {
            let list = tree.elements.len();
            tree.elements.push(Element {
                tag: tag.into(),
                ..Element::default()
            });
            let last_item = open.last().and_then(|(_, l)| tree.inside(*l).pop());
            match last_item {
                Some(item) => tree.elements[item].children.push(Child::Element(list)),
                None => out.push(Child::Element(list)),
            }
            open.push((level, list));
        }
        // The paragraph is the item, with its look.
        tree.elements[p].tag = "li".into();
        if let Some((_, list)) = open.last() {
            tree.elements[*list].children.push(Child::Element(p));
        }
    }
    tree.elements[parent].children = out;
}

/// Takes the number or bullet out of a paragraph, and answers it.
fn take_mark(tree: &mut Tree, at: usize) -> Option<String> {
    let is_mark = |e: &Element| {
        let style = e.attr("style").unwrap_or("").to_ascii_lowercase();
        let list = style.split_once("mso-list:");
        e.tag == "span" && list.is_some_and(|(_, v)| v.trim_start().starts_with("ignore"))
    };
    for e in tree.inside(at) {
        if is_mark(&tree.elements[e]) {
            let text = tree.text(e);
            let keep = |c: &Child| !matches!(c, Child::Element(i) if *i == e);
            tree.elements[at].children.retain(keep);
            return Some(text);
        }
        if let Some(text) = take_mark(tree, e) {
            return Some(text);
        }
    }
    None
}
