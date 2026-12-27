// Quicker editing (Phase 11 part 6), the part that changes the document:
// moving the selected text, changing its case, taking and giving a look
// (the format painter) and the blocks for a saved text. Each works on an
// editor `view` and its selection, whichever editor is on show, and each
// change is one undo step with a label.
import { withoutDeleted } from './trackmodel.js';
import { Fragment, Slice } from 'prosemirror-model';
import { TextSelection } from 'prosemirror-state';
import { keptAttrs, schema } from './schema.js';
import { newBlockId, nodeToBlock } from './ast.js';
import { caseUnits, moveSpaces, nextCase, wordAt } from './quickmodel.js';

/** A text from offset `from` to `to`; what is not a letter in it (a value,
 * a footnote) is U+FFFC, a line break a line end. */
const words = (node, from = 0, to = node.content.size) =>
  node.textBetween(from, to, null, (leaf) => (leaf.type === schema.nodes.line_break ? '\n' : '\ufffc'));

/** Calls `visit(node, pos, from, to)` for each paragraph, heading and list
 * item's text that `from` to `to` runs over, with the part of it (offsets
 * in its text). */
function eachText(doc, from, to, visit) {
  doc.nodesBetween(from, to, (node, pos) => {
    if (!node.isTextblock) return true;
    const start = pos + 1;
    visit(node, pos, Math.max(0, from - start), Math.min(node.content.size, to - start));
    return false;
  });
}

// ---------------------------------------------------------------- moving text

/** Blocks cut out of a paragraph, or copied, are new ones: without ids, so
 * that the original keeps its own (and what refers to it). */
function withoutIds(slice, copy) {
  const last = slice.content.childCount - 1;
  const strip = (node, cut) => (cut && 'id' in node.attrs ? node.type.create({ ...node.attrs, id: null }, node.content, node.marks) : node);
  const deep = (fragment, open) => {
    const nodes = [];
    fragment.forEach((n, _o, i) => {
      const cut = copy || (open.start && i === 0) || (open.end && i === last);
      const inner = n.type === schema.nodes.section ? n.copy(deep(n.content, open)) : n;
      nodes.push(strip(inner, cut));
    });
    return Fragment.from(nodes);
  };
  const open = { start: slice.openStart > 0, end: slice.openEnd > 0 };
  return new Slice(deep(slice.content, open), slice.openStart, slice.openEnd);
}

/** Moves the selected text to position `at`, or with `copy` puts a copy
 * there, and selects it. Whole words keep a space on either side. False,
 * with nothing done, when nothing is selected or `at` is in it. */
export function dropSelection(view, at, copy) {
  const { doc, selection, tr } = view.state;
  const { from, to, $from, $to } = selection;
  if (selection.empty || (at >= from && at <= to)) return false;
  let slice = withoutIds(selection.content(), copy);
  let [cutFrom, cutTo] = [from, to];
  if ($from.sameParent($to) && $from.parent.isTextblock) {
    const text = words($from.parent);
    const $at = doc.resolve(at);
    const there = $at.parent.isTextblock ? words($at.parent) : '';
    const put = moveSpaces(
      text.slice($from.parentOffset, $to.parentOffset),
      { before: text[$from.parentOffset - 1] ?? '', after: text[$to.parentOffset] ?? '' },
      { left: there[$at.parentOffset - 1] ?? '', right: there[$at.parentOffset] ?? '' },
    );
    if (put.takeBefore) cutFrom -= 1;
    if (put.takeAfter) cutTo += 1;
    const inline = $from.parent.content.cut($from.parentOffset, $to.parentOffset);
    const space = (s, beside) => (s ? [schema.text(s, beside.isText ? beside.marks : [])] : []);
    const all = [...space(put.lead, inline.firstChild), ...inline.content, ...space(put.trail, inline.lastChild)];
    slice = new Slice(Fragment.from(all), 0, 0);
  }
  slice = withoutDeleted(slice);
  if (!slice.size) return false;
  if (!copy) tr.delete(cutFrom, cutTo);
  const pos = tr.mapping.map(at);
  const steps = tr.mapping.maps.length;
  tr.replaceRange(pos, pos, slice);
  // From where it went in to where the last of it ends.
  const end = tr.mapping.slice(steps).map(pos);
  tr.setSelection(TextSelection.between(tr.doc.resolve(pos), tr.doc.resolve(end)));
  view.dispatch(tr.setMeta('label', copy ? 'Copy text' : 'Move text'));
  return true;
}

// ---------------------------------------------------------------- case

/** Changes the case of the selected text, or of the word at the cursor, to
 * `how`, or to the next one (Shift+F3) when it is null. False, with
 * nothing done, when there are no letters with capitals. */
export function changeCase(view, how = null) {
  const { doc, selection, tr } = view.state;
  let { from, to } = selection;
  const { $head } = selection;
  if (selection.empty && $head.parent.isTextblock) {
    const word = wordAt(words($head.parent), $head.parentOffset);
    from = $head.start() + word.from;
    to = $head.start() + word.to;
  }
  const parts = [];
  eachText(doc, from, to, (node, pos, a, b) => parts.push({ node, pos, a, b, text: words(node, a, b) }));
  const next = nextCase(parts.map((p) => p.text).join('\n'));
  if (!next) return false;
  for (const { node, pos, a, b, text } of parts) {
    const units = caseUnits(text, how || next);
    node.forEach((child, offset) => {
      const start = Math.max(a, offset);
      const end = Math.min(b, offset + child.nodeSize);
      if (!child.isText || start >= end) return;
      const put = units.slice(start - a, end - a).join('');
      if (put === child.text.slice(start - offset, end - offset)) return;
      const [f, t] = [start, end].map((o) => tr.mapping.map(pos + 1 + o));
      tr.replaceWith(f, t, schema.text(put, child.marks));
    });
  }
  if (!tr.docChanged) return true;
  const [f, t] = selection.empty ? [selection.from, selection.from] : [from, tr.mapping.map(to)];
  tr.setSelection(TextSelection.create(tr.doc, Math.min(f, tr.doc.content.size), t));
  view.dispatch(tr.setMeta('label', 'Change case'));
  return true;
}

// ---------------------------------------------------------------- format painter

/** What the painter carries of the letters' formatting: not links, index
 * terms, comments or tracked changes. */
const PAINTED = Object.values(schema.marks).filter((m) => !['link', 'index_term', 'comment', 'inserted', 'deleted', 'formatted'].includes(m.name));

/** The look of the selected text (of its first letter, and its paragraph)
 * or at the cursor: `{ marks, block }`, `block` null in a list. */
export function lookHere(view) {
  const { selection, doc, storedMarks } = view.state;
  let marks = storedMarks || selection.$from.marks();
  if (!selection.empty) {
    let first = null;
    doc.nodesBetween(selection.from, selection.to, (n) => {
      if (n.isText) first ??= n;
      return !first;
    });
    if (first) marks = first.marks;
  }
  const { parent } = selection.$from;
  const { level, style, align, format } = parent.attrs;
  let block = null;
  if (parent.type === schema.nodes.heading) block = { type: parent.type, attrs: { level, align, format } };
  if (parent.type === schema.nodes.paragraph) block = { type: parent.type, attrs: { style, align, format } };
  return { marks: marks.filter((m) => PAINTED.includes(m.type)), block };
}

/** Gives `look` to the selected text, and to the paragraphs selected
 * whole; with nothing selected, to the cursor's whole paragraph. */
export function paint(view, look) {
  const { doc, selection, tr } = view.state;
  let { from, to } = selection;
  const { $from } = selection;
  if (selection.empty) {
    if (!$from.parent.isTextblock) return;
    from = $from.start();
    to = $from.end();
  }
  eachText(doc, from, to, (node, pos, a, b) => {
    const whole = a === 0 && b === node.content.size;
    if (!look.block || !whole || node.type === schema.nodes.item_text) return;
    tr.setNodeMarkup(pos, look.block.type, { ...keptAttrs(node), ...look.block.attrs });
  });
  if (from < to) {
    for (const type of PAINTED) tr.removeMark(from, to, type);
    for (const mark of look.marks) tr.addMark(from, to, mark);
  }
  if (tr.docChanged) view.dispatch(tr.setMeta('label', 'Format painter'));
}

// ---------------------------------------------------------------- saved texts

/** The part of `node` between `from` and `to` (offsets in it) that a saved
 * text can hold, or null: words as selected, a list by whole items. */
function savable(node, from, to) {
  if (node.isTextblock) return node.cut(Math.max(0, from), Math.min(node.content.size, to));
  if (node.type === schema.nodes.equation) return node;
  if (node.type !== schema.nodes.list) return null;
  const items = [];
  node.forEach((item, offset) => {
    if (offset < to && offset + item.nodeSize > from) items.push(item);
  });
  return items.length ? node.copy(Fragment.from(items)) : null;
}

const isEmptyLine = (node) => node.isTextblock && node.content.size === 0;

/** The selection (or, with nothing selected, the cursor's paragraph) as
 * blocks for a saved text, and how many others (tables, pictures) it
 * holds. */
export function blocksToSave(view) {
  const { doc, selection } = view.state;
  const { empty } = selection;
  const nodes = [];
  let left = 0;
  doc.forEach((section, off) =>
    section.forEach((node, o) => {
      const start = off + 1 + o;
      if (start >= selection.to || start + node.nodeSize <= selection.from) return;
      const part = empty ? savable(node, 0, node.content.size) : savable(node, selection.from - start - 1, selection.to - start - 1);
      if (part) nodes.push(part);
      else left += 1;
    }),
  );
  while (nodes.length && isEmptyLine(nodes[0])) nodes.shift();
  while (nodes.length && isEmptyLine(nodes[nodes.length - 1])) nodes.pop();
  return { blocks: nodes.map((n) => ({ ...nodeToBlock(n), id: newBlockId() })), left };
}
