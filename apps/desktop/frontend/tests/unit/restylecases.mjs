// Runs a case of docs/samples/restyle-cases.json as the window does it. The
// app core runs the same cases (crates/docugrid-core/tests/restyle.rs).
import { EditorState, TextSelection } from 'prosemirror-state';
import { docToNode, nodeToBlock } from '../../src/ast.js';
import { changeList, itemTextAt, moveItemBy } from '../../src/listmodel.js';
import { withFormat } from '../../src/paragraphmodel.js';
import * as restyle from '../../src/restyle.js';
import { tracked } from '../../src/trackmodel.js';

/** The styles that the cases use, by their ids. */
export const STYLES = {
  key: { name: 'Key', kind: 'paragraph', align: 'center', text: { bold: true, color: '#112233' }, format: { space_before_pt: 12, indent_start_tenths_mm: 100 } },
  term: { name: 'Term', kind: 'character', text: { italic: true } },
};

const block = (doc, id) => {
  let at = null;
  doc.descendants((node, pos) => {
    if (node.attrs.id === id && node.type.name !== 'section') at = { node, pos };
    return at === null;
  });
  return at;
};

const place = (doc, [id, offset, path]) => {
  const { node, pos } = block(doc, id);
  return pos + (path ? itemTextAt(node, path) : 1) + offset;
};

/** What the window does, by name: `(state, dispatch, ...args)`. */
const DO = {
  switch: (state, go, type) => restyle.switchMark(type)(state, go),
  mark: (state, go, type, attrs) => go(restyle.wordsMarked(state, type, attrs)),
  clear: (state, go) => go(restyle.wordsCleared(state)),
  align: (state, go, align) => go(restyle.aligned(state, align, STYLES)),
  space: (state, go, change, off = []) => go(restyle.spaced(state, (f) => withFormat(f, { ...change, ...Object.fromEntries(off.map((k) => [k, undefined])) }), STYLES)),
  own: (state, go, id) => go(restyle.styleGiven(state, id, STYLES)),
  kind: (state, go, value) => go(restyle.kindSet(state, block(state.doc, state.selection.$from.node(2).attrs.id), value)),
  list: (state, go, ordered) => go(restyle.listToggled(state, block(state.doc, state.selection.$from.node(2).attrs.id), ordered)),
  set: (state, go, attrs) => go(restyle.blockSet(state, block(state.doc, state.selection.$from.node(2).attrs.id), attrs)),
  marker: (state, go, to) => changeList(to)(state, go),
  move: (state, go, inwards) => moveItemBy(inwards)(state, go),
};

/** `{ ask, after }`: the command that is sent, and the blocks as the window
 * then shows them. New ids are `new1`, `new2`, times `T`. */
export function runCase({ blocks, select: [from, to = from], window: [name, ...args], tracked: on }) {
  const doc = docToNode({ sections: [{ id: 's', master_page: 'report-body', blocks }] });
  let state = EditorState.create({ doc });
  state = state.apply(state.tr.setSelection(TextSelection.create(doc, place(doc, from), place(doc, to))));
  let made = null;
  DO[name](state, (tr) => (made = tr), ...args);
  const ask = made.getMeta('ask');
  const tr = on ? tracked(made, state, { author: 'Author', at: 'T' }) : made;
  const after = [];
  tr.doc.firstChild.forEach((node) => after.push(nodeToBlock(node)));
  let text = JSON.stringify({ ask, after });
  (ask.ids ?? []).forEach((id, i) => (text = text.replaceAll(id, `new${i + 1}`)));
  return JSON.parse(text);
}
