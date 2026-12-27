import assert from 'node:assert/strict';
import { test } from 'node:test';
import { EditorState, TextSelection } from 'prosemirror-state';
import { blockToNode, docToNode, nodeToBlock } from '../../src/ast.js';
import { cleanLook, isMarker, markerAt, markerText, withMarker } from '../../src/listlook.js';
import { atItemStart, changeList, flatItems, itemMarkers, itemTextAt, listHere, moveItemBy } from '../../src/listmodel.js';

const item = (text, ...children) => ({ inlines: [{ type: 'text', text }], ...(children.length && { children }) });
const list = (id, ordered, look, ...items) => ({ id, content: { type: 'list', ordered, ...(look && { look }), items } });
const docOf = (...blocks) => docToNode({ sections: [{ id: 's', master_page: 'Report Body', blocks }] });
const marks = (...blocks) => itemMarkers(docOf(...blocks)).map((m) => m.text);

/** The list as text: each item, then those under it in brackets. */
const said = (items) => items.map((i) => i.inlines.map((t) => t.text).join('') + (i.children ? `(${said(i.children)})` : '')).join(' ');

/** An editor with the cursor `offset` into the item at `path` of the first
 * block. */
function at(doc, path, offset = 0) {
  const state = EditorState.create({ doc });
  const pos = 1 + itemTextAt(doc.firstChild.firstChild, path) + offset;
  return state.apply(state.tr.setSelection(TextSelection.create(doc, pos)));
}

const run = (state, command) => {
  let next = null;
  return command(state, (tr) => (next = state.apply(tr))) ? next : null;
};

test('markers are read as their first item', () => {
  for (const m of ['1.', '1)', '(1)', 'a)', '(a)', 'A.', 'I)', '1.1', '•', '★', '*']) assert.ok(isMarker(m), m);
  for (const m of ['', '1', 'a', '2.', '((1)', '(1.', 'ab', '••', ' ', '\u200b', 'ক', null]) assert.ok(!isMarker(m), String(m));
});

test('numbers are written as Typst and Word do', () => {
  assert.equal(markerText('a)', [27]), 'aa)');
  assert.equal(markerText('A.', [3]), 'C.');
  assert.equal(markerText('(i)', [14]), '(xiv)');
  assert.equal(markerText('1.1', [2, 1, 3]), '2.1.3');
  assert.equal(markerText('–', [2]), '–');
});

test('a look keeps only what differs from an automatic list', () => {
  assert.equal(cleanLook({ markers: ['1.', '1.'], start: 1 }, true), null);
  assert.deepEqual(cleanLook({ markers: ['1.', 'a.', '1.'] }, true), { markers: ['1.', 'a.'] });
  assert.equal(cleanLook({ markers: ['•', '‣'], start: 4 }, false), null);
  assert.equal(cleanLook({ markers: ['•'] }, true), null, 'a bullet in a numbered list');
  assert.deepEqual(cleanLook({ start: 4, continues: true }, true), { continues: true });
});

test('a marker is set for one level, and turns the list over at the first', () => {
  assert.deepEqual(withMarker({ ordered: true, look: null }, 1, 'a)'), { ordered: true, look: { markers: ['1.', 'a)'] } });
  assert.deepEqual(withMarker({ ordered: true, look: { markers: ['a)', 'i.'], start: 3 } }, 0, '–'), { ordered: false, look: { markers: ['–'] } });
  assert.deepEqual(withMarker({ ordered: true, look: { markers: ['a)', 'i.'] } }, 0, '1.1'), { ordered: true, look: { markers: ['1.1'] } });
  assert.equal(markerAt({ markers: ['1.1'] }, true, 4), '1.1');
});

test('each item shows what the pages show', () => {
  assert.deepEqual(marks(list('a', true, { markers: ['1.1'] }, item('x', item('y', item('z')), item('w')), item('v'))), ['1', '1.1', '1.1.1', '1.2', '2']);
  assert.deepEqual(marks(list('a', true, { markers: ['1.', 'a)', '•'] }, item('x', item('y', item('z'))))), ['1.', 'a)', '•']);
  assert.deepEqual(marks(list('a', false, null, item('x', item('y', item('z', item('w')))))), ['•', '‣', '–', '•']);
  assert.deepEqual(
    marks(list('a', true, null, item('x'), item('y')), list('b', true, { markers: ['a)'] }, item('l')), list('c', true, { continues: true }, item('z')), list('d', true, { start: 9 }, item('n')), list('e', true, null, item('p'))),
    ['1.', '2.', 'a)', '3.', '9.', '1.'],
  );
});

test('an item goes under the one above, and out again after it', () => {
  const doc = docOf(list('l', true, null, item('a'), item('b', item('c')), item('d')));
  const items = (state) => said(nodeToBlock(state.doc.firstChild.firstChild).content.items);
  const inside = run(at(doc, [1], 1), moveItemBy(true));
  assert.equal(items(inside), 'a(b(c)) d');
  assert.deepEqual(listHere(inside).path, [0, 0]);
  assert.equal(inside.selection.$from.parentOffset, 1);
  assert.equal(items(run(inside, moveItemBy(false))), 'a b(c) d');
  // Those after it under the same item go along under it.
  const two = docOf(list('l', true, null, item('a', item('b'), item('c'), item('d')), item('e')));
  const out = run(at(two, [0, 1]), moveItemBy(false));
  assert.equal(items(out), 'a(b) c(d) e');
  assert.deepEqual(listHere(out).path, [1]);
  assert.deepEqual(flatItems(two.firstChild.firstChild).map((i) => i.firstChild.textContent), ['a', 'b', 'c', 'd', 'e']);
  assert.equal(run(at(two, [0]), moveItemBy(true)), null, 'nothing above the first');
  assert.equal(run(at(two, [1]), moveItemBy(false)), null, 'out already');
  assert.ok(atItemStart(at(two, [1])) && !atItemStart(at(two, [1], 1)));
});

test('a list goes no deeper than the app core takes', () => {
  let deep = item('8');
  for (let n = 7; n > 0; n -= 1) deep = item(String(n), deep);
  const doc = docOf(list('l', false, null, item('a'), deep));
  assert.equal(run(at(doc, [1]), moveItemBy(true)), null);
});

test('a format is given to a list, or makes one', () => {
  const lettered = changeList((l, level) => withMarker(l, level, 'a)'));
  const listed = run(at(docOf(list('l', true, null, item('a', item('b')))), [0, 0]), lettered);
  assert.deepEqual(nodeToBlock(listed.doc.firstChild.firstChild).content.look, { markers: ['1.', 'a)'] });
  const doc = docOf({ id: 'p', content: { type: 'paragraph', inlines: [{ type: 'text', text: 'one' }] } });
  const state = EditorState.create({ doc });
  const made = run(state.apply(state.tr.setSelection(TextSelection.create(doc, 4))), lettered);
  const block = nodeToBlock(made.doc.firstChild.firstChild);
  assert.deepEqual([block.id, block.content.ordered, block.content.look, said(block.content.items)], ['p', true, { markers: ['a)'] }, 'one']);
  assert.equal(made.selection.$from.parentOffset, 2);
});

test('a look goes to the app core and back unchanged', () => {
  const b = list('l', true, { markers: ['(i)', '–'], start: 5 }, item('x'));
  assert.deepEqual(nodeToBlock(blockToNode(b)).content, b.content);
});
