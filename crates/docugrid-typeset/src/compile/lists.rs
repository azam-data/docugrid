//! Lists: their items, and what stands before each (Phase 12).

use std::fmt::Write as _;

use docugrid_ast::{Block, BlockId, ListItem, ListLook, Marker, Marks};

use super::{CompileError, Ctx, lit};
use crate::textmap::Slot;

/// How a whole list is marked.
struct Marked<'a> {
    ordered: bool,
    look: &'a ListLook,
    /// Its first number.
    start: u32,
    /// The look its paragraph style gives numbers and bullets.
    words: Option<Marks>,
}

/// The part of a style's look that numbers and bullets take, as in the Word
/// copy.
#[must_use]
pub fn marker_look(style: &Marks) -> Marks {
    Marks {
        bold: style.bold,
        italic: style.italic,
        color: style.color.clone(),
        font: style.font.clone(),
        size_half_pt: style.size_half_pt,
        ..Marks::default()
    }
}

impl Ctx<'_> {
    pub(super) fn list(
        &mut self,
        block: &Block,
        ordered: bool,
        look: &ListLook,
        items: &[ListItem],
    ) -> Result<String, CompileError> {
        let marked = Marked {
            ordered,
            look,
            start: self
                .list_starts
                .get(block.id.as_str())
                .copied()
                .unwrap_or(1),
            words: self
                .style_text
                .as_ref()
                .map(marker_look)
                .filter(|m| !m.is_plain()),
        };
        self.list_items(&marked, items, &block.id, &[])
    }

    /// The items of one level; `path` is where they sit in the block's item
    /// tree.
    fn list_items(
        &mut self,
        list: &Marked<'_>,
        items: &[ListItem],
        id: &BlockId,
        path: &[usize],
    ) -> Result<String, CompileError> {
        let mut s = self.list_call(list, path.len());
        for (n, it) in items.iter().enumerate() {
            let mut item = path.to_vec();
            item.push(n);
            self.slot = Slot::Item(item.clone());
            if n > 0 {
                s.push_str(", ");
            }
            s.push('[');
            s.push_str(&self.inlines(&it.inlines, id)?);
            s.push_str(&self.empty_line(&it.inlines, id));
            s.push_str(&self.end_sign(it.track.inserted.as_ref(), it.track.deleted.as_ref()));
            if !it.children.is_empty() {
                s.push(' ');
                s.push_str(&self.list_items(list, &it.children, id, &item)?);
            }
            if path.is_empty() && n + 1 == items.len() {
                s.push_str(&std::mem::take(&mut self.list_end));
            }
            s.push(']');
        }
        s.push_str(");");
        Ok(s)
    }

    /// The start of the call that makes the items at `level`, up to them.
    fn list_call(&mut self, list: &Marked<'_>, level: usize) -> String {
        let marker = list.look.marker(list.ordered, level);
        let mut s = format!("#{}(", if marker.is_number() { "enum" } else { "list" });
        if level == 0 && list.start != 1 {
            let _ = write!(s, "start: {}, ", list.start);
        }
        // Without these, Typst's own, which are the usual ones.
        let usual = list.look.markers.is_empty() && list.words.is_none();
        if usual {
            return s;
        }
        match marker {
            Marker::Bullet(c) => {
                let sign = format!("#{};", lit(&c.to_string()));
                let sign = self.marker_text(sign, list);
                let _ = write!(s, "marker: [{sign}], ");
            }
            Marker::Number(..) | Marker::Outline => {
                let pattern = lit(&marker.to_string());
                let numbering = if list.words.is_some() {
                    let number = format!("#numbering({pattern}, ..n);");
                    format!("(..n) => [{}]", self.marker_text(number, list))
                } else {
                    pattern
                };
                let full = if marker == Marker::Outline {
                    "full: true, "
                } else {
                    ""
                };
                let _ = write!(s, "{full}numbering: {numbering}, ");
            }
        }
        s
    }

    fn marker_text(&mut self, s: String, list: &Marked<'_>) -> String {
        match &list.words {
            Some(look) => self.marked(s, look),
            None => s,
        }
    }
}
