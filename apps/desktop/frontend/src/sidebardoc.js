// Sidebars, pull quotes and key figures (Phase 14) in the editor's document:
// each change as a transaction, and the plugin that keeps new text in the box
// it was put in. No page and no mouse here (`sidebartab.js` is the tab).
//
// A block says which box it is in with its `sidebar` attribute; blocks one
// after another that say the same are one box, which stands beside the block
// above it.
import { Plugin, TextSelection } from 'prosemirror-state';
import { schema } from './schema.js';
import { cleanSidebar, newSidebar, sameSidebar, sidebarRun } from './sidebarmodel.js';

/** The box round the block at `pos` (of a block): `{ box, blocks, section }`
 * with `blocks` as `{ node, pos }`, or null when it is in none. */
export function sidebarAt(doc, pos) {
  const $pos = doc.resolve(pos);
  const section = $pos.parent;
  const boxes = [];
  section.forEach((b) => boxes.push(b.attrs.sidebar ?? null));
  const run = sidebarRun(boxes, $pos.index());
  if (!run) return null;
  const blocks = [];
  section.forEach((node, offset, i) => {
    if (i >= run[0] && i < run[1]) blocks.push({ node, pos: $pos.start() + offset });
  });
  return { box: boxes[run[0]], blocks, section };
}

/** The box that the cursor is in, or null. */
const here = (state) => {
  const { $from } = state.selection;
  return $from.depth < 2 ? null : sidebarAt(state.doc, $from.before(2));
};

/** Puts a new box after the block at `pos` (and after the boxes beside it),
 * with the cursor in it. `text` goes in it: words for a pull quote. `id` is
 * the new paragraph's, for the core's `insert`. */
export function addSidebar(state, pos, kind, color, text = '', id = null) {
  const { doc, tr } = state;
  let at = pos + doc.nodeAt(pos).nodeSize;
  for (let next = doc.nodeAt(at); next?.attrs.sidebar && at < doc.resolve(pos).end(); next = doc.nodeAt(at)) at += next.nodeSize;
  const sidebar = cleanSidebar(newSidebar(kind, color));
  tr.insert(at, schema.nodes.paragraph.create({ id, sidebar }, text ? schema.text(text) : null));
  tr.setSelection(TextSelection.create(tr.doc, at + 1 + text.length));
  return tr.setMeta('label', { sidebar: 'Insert sidebar', quote: 'Insert pull quote', key_figure: 'Insert key figure' }[kind]);
}

/** Gives every block of the box (`sidebarAt`) the look `next`; null takes them
 * out of it, and they stay as paragraphs of the text. */
export function setSidebar(state, { blocks }, next, label) {
  const { tr } = state;
  for (const { pos } of blocks) tr.setNodeAttribute(pos, 'sidebar', cleanSidebar(next));
  return tr.setMeta('label', label);
}

/** Takes the box out with its text. */
export function removeSidebar(state, { blocks, section }) {
  const { tr } = state;
  const from = blocks[0].pos;
  const last = blocks.at(-1);
  const to = last.pos + last.node.nodeSize;
  // A section keeps at least one block.
  if (blocks.length === section.childCount) tr.replaceWith(from, to, schema.nodes.paragraph.create());
  else tr.delete(from, to);
  return tr.setMeta('label', 'Delete sidebar');
}

/** Enter on an empty line at the end of a box goes on below it, in the text;
 * a box of one empty line stays. */
export function leaveSidebar(state, dispatch) {
  const { empty, $from } = state.selection;
  const run = empty && $from.depth === 2 && $from.parent.type === schema.nodes.paragraph && !$from.parent.content.size && here(state);
  if (!run || run.blocks.length < 2 || run.blocks.at(-1).pos !== $from.before(2)) return false;
  dispatch?.(state.tr.setNodeAttribute($from.before(2), 'sidebar', null).scrollIntoView());
  return true;
}

/** Whether the cursor is at the very start (`back`) or end of a box's or the
 * text's side of its edge, where Backspace or Delete would join the text of
 * the box with that beside it. An empty line may go. */
export function atSidebarEdge(state, back) {
  const { empty, $head } = state.selection;
  if (!empty || $head.depth < 2 || $head.parentOffset !== (back ? 0 : $head.parent.content.size)) return false;
  // In a list Backspace first moves the item out, as elsewhere.
  if (back && $head.depth > 2) return false;
  for (let d = 2; d < $head.depth; d += 1) if ($head.index(d) !== $head.node(d).childCount - 1) return false;
  const section = $head.node(1);
  const block = $head.node(2);
  const next = section.maybeChild($head.index(1) + (back ? -1 : 1));
  if (!next || sameSidebar(block.attrs.sidebar, next.attrs.sidebar)) return false;
  return [block, next].every((b) => !b.isTextblock || b.content.size > 0);
}

/** Where a block that a box can't hold goes, put in at the end of the block at
 * `pos`: after the box. */
export function belowSidebar(doc, pos) {
  const last = sidebarAt(doc, pos)?.blocks.at(-1);
  return last ? last.pos + last.node.nodeSize : pos + doc.nodeAt(pos).nodeSize;
}

/** Text put in while the cursor is in a box (Enter, a paste) is in it too. */
export const sidebarPlugin = new Plugin({
  appendTransaction(trs, old, state) {
    if (!trs.some((t) => t.docChanged && !t.getMeta('remote'))) return null;
    const { $from } = old.selection;
    const box = $from.depth >= 2 && $from.node(2).attrs.sidebar;
    if (!box) return null;
    const before = new Set();
    $from.node(1).forEach((b) => before.add(b.attrs.id));
    const { id } = $from.node(2).attrs;
    let tr = null;
    state.doc.forEach((section, at) => {
      let inside = false;
      section.forEach((b, offset) => {
        const { sidebar } = b.attrs;
        if (b.attrs.id === id) {
          inside = sameSidebar(sidebar, box);
          return;
        }
        if (!inside || sameSidebar(sidebar, box)) return;
        const isNew = !sidebar && 'sidebar' in b.attrs && !before.has(b.attrs.id);
        if (isNew) tr = (tr || state.tr).setNodeAttribute(at + 1 + offset, 'sidebar', box);
        else inside = false;
      });
    });
    return tr;
  },
});
