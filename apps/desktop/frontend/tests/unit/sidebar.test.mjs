// Sidebars, pull quotes and key figures (Phase 14): `sidebarmodel.js` and the
// document's side, `sidebardoc.js`.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { chainCommands, splitBlockAs } from 'prosemirror-commands';
import { EditorState, TextSelection } from 'prosemirror-state';
import { docToNode, nodeToBlock } from '../../src/ast.js';
import { cleanSidebar, newSidebar, readSidebar, sidebarRun } from '../../src/sidebarmodel.js';
import { addSidebar, atSidebarEdge, belowSidebar, leaveSidebar, removeSidebar, setSidebar, sidebarAt, sidebarPlugin } from '../../src/sidebardoc.js';
import { schema } from '../../src/schema.js';

const BOX = { side: 'right', width: 600 };
const para = (id, text, sidebar) => ({ id, ...(sidebar && { sidebar }), content: { type: 'paragraph', inlines: text ? [{ type: 'text', text }] : [] } });

/** An editor with these blocks and the cursor `offset` into block `at`. */
function editor(blocks, at = 0, offset = 0) {
  const doc = docToNode({ sections: [{ id: 's', master_page: 'report-body', blocks }] });
  const state = EditorState.create({ doc, plugins: [sidebarPlugin] });
  return state.apply(state.tr.setSelection(TextSelection.create(doc, start(state, at) + 1 + offset)));
}
const start = (state, at) => {
  let pos = 1;
  for (let i = 0; i < at; i += 1) pos += state.doc.firstChild.child(i).nodeSize;
  return pos;
};
/** Each block's text, in brackets when it is in a box. */
const shape = (state) => {
  const out = [];
  state.doc.firstChild.forEach((b) => out.push(b.attrs.sidebar ? `[${b.textContent}]` : b.textContent));
  return out;
};
const run = (state, command) => {
  let next = state;
  const done = command(state, (tr) => (next = state.apply(tr)));
  return { done, state: next };
};

test('a box is kept as the app core has it', () => {
  assert.deepEqual(cleanSidebar({ inset: 40, width: 600, fill: '#EEF3F8', side: 'left', text: 'normal', line: null, other: 1 }), { side: 'left', width: 600, fill: '#EEF3F8', inset: 40 });
  assert.equal(cleanSidebar({ width: 100 }), null);
  assert.equal(readSidebar('{'), null);
  assert.deepEqual(cleanSidebar(newSidebar('quote', '#123456')), { side: 'right', width: 600, text: 'quote', line: { color: '#123456', width: 5 }, inset: 20 });
  const [block] = [para('a', 'Text', newSidebar('key_figure'))].map((b) => nodeToBlock(docToNode({ sections: [{ id: 's', master_page: 'm', blocks: [b] }] }).firstChild.firstChild));
  assert.deepEqual(block.sidebar, cleanSidebar(newSidebar('key_figure')));
});

test('blocks one after another that say the same are one box', () => {
  const other = { ...BOX, width: 700 };
  const boxes = [null, BOX, { ...BOX }, other, null, BOX];
  assert.equal(sidebarRun(boxes, 0), null);
  assert.deepEqual(sidebarRun(boxes, 2), [1, 3]);
  assert.deepEqual(sidebarRun(boxes, 3), [3, 4]);
  assert.deepEqual(sidebarRun(boxes, 5), [5, 6]);
});

test('a new box goes after the block with the cursor and the boxes beside it', () => {
  let state = editor([para('a', 'Above'), para('b', 'Box', { ...BOX, width: 700 }), para('c', 'Below')]);
  state = state.apply(addSidebar(state, start(state, 0), 'quote', '#123456', 'Words'));
  assert.deepEqual(shape(state), ['Above', '[Box]', '[Words]', 'Below']);
  assert.equal(state.selection.$from.parent.textContent, 'Words');
  // At the end of the section.
  state = editor([para('a', 'Only')]);
  state = state.apply(addSidebar(state, start(state, 0), 'sidebar'));
  assert.deepEqual(shape(state), ['Only', '[]']);
});

test('its look changes as one, and it goes into the text or away', () => {
  const blocks = [para('a', 'Above'), para('b', 'One', BOX), para('c', 'Two', BOX), para('d', 'Below')];
  const state = editor(blocks);
  const box = () => sidebarAt(state.doc, start(state, 2));
  const left = state.apply(setSidebar(state, box(), { ...BOX, side: 'left' }, 'Move'));
  assert.deepEqual([1, 2].map((i) => left.doc.firstChild.child(i).attrs.sidebar.side), ['left', 'left']);
  assert.deepEqual(shape(state.apply(setSidebar(state, box(), null, 'Out'))), ['Above', 'One', 'Two', 'Below']);
  assert.deepEqual(shape(state.apply(removeSidebar(state, box()))), ['Above', 'Below']);
  const alone = editor([para('b', 'One', BOX)]);
  assert.deepEqual(shape(alone.apply(removeSidebar(alone, sidebarAt(alone.doc, 1)))), ['']);
  assert.equal(belowSidebar(state.doc, start(state, 1)), start(state, 3));
  assert.equal(belowSidebar(state.doc, start(state, 0)), start(state, 1));
});

test('Enter stays in the box, and on an empty last line leaves it', () => {
  const enter = chainCommands(leaveSidebar, splitBlockAs());
  let { state } = run(editor([para('a', 'Above'), para('b', 'One', BOX), para('c', 'Below')], 1, 3), enter);
  assert.deepEqual(shape(state), ['Above', '[One]', '[]', 'Below']);
  ({ state } = run(state, enter));
  assert.deepEqual(shape(state), ['Above', '[One]', '', 'Below']);
  // Below the box, a new line is in the text.
  ({ state } = run(editor([para('a', 'Above'), para('b', 'One', BOX), para('c', 'Below')], 2, 0), enter));
  assert.deepEqual(shape(state), ['Above', '[One]', '', 'Below']);
  // In the middle of it.
  ({ state } = run(editor([para('b', 'One', BOX), para('c', 'Two', BOX)], 0, 2), enter));
  assert.deepEqual(shape(state), ['[On]', '[e]', '[Two]']);
});

test('text pasted in a box is in it', () => {
  const state = editor([para('b', 'One', BOX), para('c', 'Below')], 0, 3);
  const slice = schema.nodes.doc.create(null, docToNode({ sections: [{ id: 'x', master_page: 'm', blocks: [para('p', 'First'), para('q', 'Second')] }] }).content).slice(2, 16);
  const next = state.apply(state.tr.replaceSelection(slice));
  assert.ok(shape(next).slice(0, -1).every((t) => t.startsWith('[')), JSON.stringify(shape(next)));
  assert.equal(shape(next).at(-1), 'Below');
});

test('Backspace and Delete don’t join a box with the text', () => {
  const blocks = [para('a', 'Above'), para('b', 'One', BOX), para('c', 'Two', BOX), para('d', '')];
  assert.ok(atSidebarEdge(editor(blocks, 1, 0), true));
  assert.ok(atSidebarEdge(editor(blocks, 0, 5), false));
  assert.ok(!atSidebarEdge(editor(blocks, 2, 0), true), 'in the box');
  assert.ok(!atSidebarEdge(editor(blocks, 0, 2), false), 'not at the end');
  assert.ok(!atSidebarEdge(editor(blocks, 3, 0), true), 'an empty line may go');
});
