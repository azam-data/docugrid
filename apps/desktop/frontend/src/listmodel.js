// The lists of the classic editor's document (Phase 12): what stands before
// each item, moving an item a level in or out, and changing how a list is
// marked. No page and no state of its own, so it is unit tested; the rules
// for what a list looks like are `listlook.js`'s.
import { Fragment } from 'prosemirror-model';
import { TextSelection } from 'prosemirror-state';
import { cleanLook, isNumber, markerAt, markerText, MAX_LEVELS, withMarker } from './listlook.js';
import { listOf, schema } from './schema.js';

/** What stands before each item of the document's lists, as
 * `{ pos, size, text }` of the item. */
export function itemMarkers(doc) {
  const out = [];
  // The number after the last list's, by how its items are numbered.
  const next = new Map();
  const items = ({ look, ordered }, node, at, level, above, first) => {
    const marker = markerAt(look, ordered, level);
    node.forEach((item, offset, i) => {
      const numbers = isNumber(marker) ? [...above, first + i] : above;
      const pos = at + 1 + offset;
      out.push({ pos, size: item.nodeSize, text: markerText(marker, numbers) });
      if (item.childCount > 1) items({ look, ordered }, item.child(1), pos + 1 + item.child(0).nodeSize, level + 1, numbers, 1);
    });
  };
  doc.forEach((section, from) =>
    section.forEach((block, offset) => {
      if (block.type !== schema.nodes.list) return;
      const { look, ordered } = block.attrs;
      const kind = markerAt(look, ordered, 0);
      const first = look?.start ?? ((look?.continues && next.get(kind)) || 1);
      if (ordered) next.set(kind, first + block.childCount);
      items(block.attrs, block, from + 1 + offset, 0, [], first);
    }),
  );
  return out;
}

const depthOf = (item) => 1 + (item.childCount > 1 ? Math.max(...item.child(1).content.content.map(depthOf)) : 0);

/** `item` with `more` items after those it has under it. */
function withUnder(item, more) {
  if (!more.length) return item;
  const under = item.childCount > 1 ? item.child(1).content.content : [];
  return item.type.create(item.attrs, [item.firstChild, schema.nodes.sublist.create(null, [...under, ...more])]);
}

/** The items `list` with the one at `path` moved a level in or out, and
 * what is under it: `{ items, path }`, or null when it can't. */
function moved(list, path, inwards) {
  const [i, ...rest] = path;
  const put = (from, count, ...items) => [...list.slice(0, from), ...items, ...list.slice(from + count)];
  if (!rest.length) {
    if (!inwards || !i) return null;
    const before = list[i - 1];
    const at = before.childCount > 1 ? before.child(1).childCount : 0;
    return { items: put(i - 1, 2, withUnder(before, [list[i]])), path: [i - 1, at] };
  }
  const under = list[i].child(1).content.content;
  if (!inwards && rest.length === 1) {
    // Out: after the item it was under; those after it go under it.
    const [k] = rest;
    const left = under.slice(0, k);
    const parent = list[i].type.create(list[i].attrs, [list[i].firstChild, ...(left.length ? [schema.nodes.sublist.create(null, left)] : [])]);
    return { items: put(i, 1, parent, withUnder(under[k], under.slice(k + 1))), path: [i + 1] };
  }
  const inner = moved(under, rest, inwards);
  if (!inner) return null;
  const item = list[i].type.create(list[i].attrs, [list[i].firstChild, schema.nodes.sublist.create(null, inner.items)]);
  return { items: put(i, 1, item), path: [i, ...inner.path] };
}

/** The list `node` with its item at `path` moved a level in or out, as
 * `{ node, path }`; null when it can't be. */
export function moveItem(node, path, inwards) {
  const next = moved(node.content.content, path, inwards);
  if (!next || Math.max(...next.items.map(depthOf)) > MAX_LEVELS) return null;
  return { node: node.copy(Fragment.from(next.items)), path: next.path };
}

/** The items of `list` and of the lists under it, one after the other. */
export const flatItems = (list) => list.content.content.flatMap((item) => [item, ...(item.childCount > 1 ? flatItems(item.child(1)) : [])]);

/** The list the cursor is in, as `{ node, pos, path }`; `path` is where its
 * item is, and as long as the item's level. Null outside a list. */
export function listHere({ selection: { $from } }) {
  if ($from.depth < 2 || $from.node(2).type !== schema.nodes.list) return null;
  const path = [];
  for (let d = 2; d < $from.depth; d += 2) path.push($from.index(d));
  return { node: $from.node(2), pos: $from.before(2), path };
}

/** Where the text of the item at `path` starts in the list `node`, from the
 * start of the list. */
export function itemTextAt(node, path) {
  let at = 1;
  let list = node;
  path.forEach((index, n) => {
    for (let i = 0; i < index; i += 1) at += list.child(i).nodeSize;
    const item = list.child(index);
    at += 1;
    if (n < path.length - 1) {
      at += item.firstChild.nodeSize + 1;
      list = item.child(1);
    }
  });
  return at + 1;
}

/** A command that moves the cursor's item a level in or out. */
export const moveItemBy = (inwards) => (state, dispatch) => {
  const here = listHere(state);
  const next = here?.path.length && moveItem(here.node, here.path, inwards);
  if (!next) return false;
  if (dispatch) {
    const offset = state.selection.$from.parentOffset;
    const tr = state.tr.replaceWith(here.pos, here.pos + here.node.nodeSize, next.node);
    tr.setSelection(TextSelection.create(tr.doc, here.pos + itemTextAt(next.node, next.path) + offset));
    tr.setMeta('ask', { cmd: 'move_list_item', block: here.node.attrs.id, item: here.path, inwards });
    dispatch(tr.setMeta('label', 'List level').scrollIntoView());
  }
  return true;
};

/** Whether the cursor is at the start of a list item, where Tab moves it. */
export const atItemStart = ({ selection: { $from, empty } }) => empty && $from.parent.type === schema.nodes.item_text && $from.parentOffset === 0;

/** `{ ordered, look }` of a list, marked as `to` says: `{ marker }` before
 * the items at `level`, or numbered from `{ start }` or `{ continues }`. */
function markedAs({ ordered, look }, level, { marker, ...from }) {
  if (marker) return withMarker({ ordered, look }, level, marker);
  return { ordered: true, look: cleanLook({ markers: ordered ? look?.markers : [], ...from }, true) };
}

/** A command that marks the cursor's list as `to` says (`markedAs`), at its
 * item's level; a paragraph or heading becomes a list first. */
export const changeList = (to) => (state, dispatch) => {
  const { tr, selection } = state;
  const here = listHere(state);
  const level = Math.max(here?.path.length ?? 1, 1) - 1;
  const asked = (id) => tr.setMeta('ask', { cmd: 'format_list', block: id, ...to, ...(to.marker && { level: level + 1 }) }).setMeta('label', 'List format');
  if (here) {
    const { ordered, look } = markedAs(here.node.attrs, level, to);
    tr.setNodeMarkup(here.pos, null, { ...here.node.attrs, ordered, look });
    if (dispatch) dispatch(asked(here.node.attrs.id));
    return true;
  }
  const { $from } = selection;
  if ($from.depth !== 2 || !$from.parent.isTextblock) return false;
  const { ordered, look } = markedAs({ ordered: false, look: null }, 0, to);
  if (dispatch) {
    const pos = $from.before();
    tr.replaceWith(pos, $from.after(), listOf($from.parent, ordered, $from.parent.content, look));
    tr.setSelection(TextSelection.create(tr.doc, pos + 3 + $from.parentOffset));
    dispatch(asked($from.parent.attrs.id));
  }
  return true;
};
