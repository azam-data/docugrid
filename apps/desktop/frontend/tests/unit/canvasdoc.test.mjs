// Free-layout pages in the editor's document: after every edit each block is
// in one frame and a frame's blocks stand together, as Rust checks.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { splitBlock, joinBackward } from 'prosemirror-commands';
import { EditorState, Plugin, TextSelection } from 'prosemirror-state';
import { schema } from '../../src/schema.js';
import { diff, docToNode, snapshot } from '../../src/ast.js';
import { tracked } from '../../src/trackmodel.js';
import { addFrame, addPage, addSection, atFrameEdge, canvasPlugin, canvasSection, canvasSections, changeFrame, frameOfBlock, kindOf, moveReading, removeFrame, removePage } from '../../src/canvasdoc.js';

const P = (id, text) => ({ id, content: { type: 'paragraph', inlines: text ? [{ type: 'text', text }] : [] } });
const F = (id, blocks, x = 0) => ({ id, rect: { x, y: 0, w: 500, h: 500 }, content: { type: 'blocks', blocks } });
const S = (id) => ({ id, rect: { x: 0, y: 0, w: 500, h: 500 }, content: { type: 'shape', shape: 'ellipse' } });
const para = (text, id = null) => schema.nodes.paragraph.create({ id }, text ? schema.text(text) : null);

const waiting = new Set();
const waits = (node) => waiting.has(node.attrs.id) && node.content.size === 0;
const line = () => {
  const node = para('', `wait${waiting.size}`);
  waiting.add(node.attrs.id);
  return node;
};

let made = 0;
/** Gives new and copied blocks an id, as the editor's own plugin does. */
const ids = new Plugin({
  appendTransaction(_trs, _old, state) {
    const seen = new Set();
    let tr = null;
    state.doc.descendants((node, pos) => {
      if (node.type === schema.nodes.section) return true;
      if (!node.attrs.id || seen.has(node.attrs.id)) tr = (tr || state.tr).setNodeMarkup(pos, null, { ...node.attrs, id: `new${(made += 1)}` });
      else seen.add(node.attrs.id);
      return false;
    });
    return tr;
  },
});

const refused = [];
function open(...sections) {
  refused.length = 0;
  const plugins = [ids, canvasPlugin({ waits, refuse: (m) => refused.push(m) })];
  return EditorState.create({ doc: docToNode({ sections: sections.map((s) => ({ master_page: 'report-body', ...s })) }), plugins });
}

const free = (pages, blocks) => ({ id: 'c', canvas: { pages: pages.map((frames) => ({ frames })) }, blocks });

/** The frames' blocks, page by page, after checking them as canvas.rs does. */
function frames(state, id = 'c') {
  const s = canvasSection(state.doc, id);
  const order = [];
  s.node.forEach((b) => !waits(b) && order.push(b.attrs.id));
  const shown = s.canvas.pages.flatMap((p) => p.frames).filter((f) => f.content.type === 'blocks');
  for (const f of shown) {
    const at = f.content.blocks.map((b) => order.indexOf(b));
    assert.ok(at.length && at[0] >= 0 && at.every((n, i) => i === 0 || n === at[i - 1] + 1), `${f.id}: ${f.content.blocks} in ${order}`);
  }
  assert.equal(shown.flatMap((f) => f.content.blocks).length, order.length, 'every block in one frame');
  return s.canvas.pages.map((p) => p.frames.map((f) => (f.content.blocks ? `${f.id}:${f.content.blocks}` : f.id)).join(' '));
}

const cursor = (state, id, offset) => {
  let at = 0;
  state.doc.descendants((n, pos) => {
    if (n.attrs.id === id) at = pos + 1 + offset;
  });
  return state.apply(state.tr.setSelection(TextSelection.create(state.doc, at)));
};
const run = (state, command) => {
  let next = state;
  command(state, (tr) => (next = state.apply(tr)));
  return next;
};
const two = () => open(free([[F('f', ['a', 'b']), S('dot'), F('g', ['c'], 600)]], [P('a', 'One'), P('b', 'Two'), P('c', 'Three')]));

test('Enter keeps the new paragraph in its frame, and Rust gets both at once', () => {
  let state = two();
  const before = snapshot(state.doc);
  state = run(cursor(state, 'b', 3), splitBlock);
  const [page] = frames(state);
  assert.match(page, /^f:a,b,new\d+ dot g:c$/);
  assert.deepEqual(diff(before, snapshot(state.doc)).map((c) => c.op), ['insert_block', 'set_canvas']);
});

test('Backspace joins paragraphs of one frame, never of two', () => {
  let state = cursor(two(), 'b', 0);
  assert.equal(atFrameEdge(state, true), false);
  state = run(state, joinBackward);
  assert.deepEqual(frames(state), ['f:a dot g:c']);
  assert.equal(atFrameEdge(cursor(state, 'c', 0), true), true);
  assert.equal(atFrameEdge(cursor(state, 'c', 1), true), false);
  assert.equal(atFrameEdge(cursor(state, 'a', 6), false), true);
});

test('a block moved among another frame’s goes in that frame; an emptied frame goes', () => {
  let state = two();
  const s = canvasSection(state.doc, 'c');
  // c in front of b.
  const [a, b, c] = [0, 1, 2].map((i) => s.node.child(i));
  state = state.apply(state.tr.replaceWith(1, s.node.nodeSize - 1, [a, c, b]));
  frames(state);
  state = state.apply(state.tr.delete(1, 1 + a.nodeSize + c.nodeSize));
  assert.equal(frames(state).join().match(/:/g).length, 1);
});

test('frames are added, changed and taken out with their blocks', () => {
  let state = two();
  const add = addFrame(state, canvasSection(state.doc, 'c'), 0, 'text', { x: 1, y: 2, w: 300, h: 200 }, para('New'), waits);
  state = state.apply(add.tr);
  assert.deepEqual(frames(state), [`f:a,b dot g:c ${add.frame}:${add.block}`]);
  assert.equal(frameOfBlock(state.doc, add.block).frame.inset, 20);
  const s = () => canvasSection(state.doc, 'c');
  assert.equal(changeFrame(state, s(), 'f', (f) => ({ ...f, locked: false, fill: null }), 'x'), null, 'nothing changed');
  state = state.apply(changeFrame(state, s(), 'f', (f) => ({ ...f, fill: '#FFFFFF', line: null }), 'x'));
  assert.deepEqual(Object.keys(s().canvas.pages[0].frames[0]), ['id', 'rect', 'fill', 'content']);
  state = state.apply(removeFrame(state, s(), 'f', line()));
  state = state.apply(removeFrame(state, s(), 'dot', line()));
  assert.deepEqual(frames(state), [`g:c ${add.frame}:${add.block}`]);
});

test('a new page starts empty; its first frame takes the place of the empty line', () => {
  let state = open({ id: 's', blocks: [P('p', 'Text')] });
  const before = snapshot(state.doc);
  const { tr, section } = addSection(state, state.doc.content.size, 'landscape', line());
  state = state.apply(tr);
  assert.deepEqual(frames(state, section), ['']);
  assert.deepEqual(diff(before, snapshot(state.doc).map((s) => ({ ...s, blocks: s.blocks.filter((b) => !waits(b.node)) }))).map((c) => c.op), ['insert_section', 'set_canvas']);
  const put = (kind, node) => {
    const add = addFrame(state, canvasSection(state.doc, section), 0, kind, { x: 0, y: 0, w: 300, h: 200 }, node, waits);
    state = state.apply(add.tr);
    return add;
  };
  const shape = put('ellipse', null);
  assert.deepEqual(frames(state, section), [shape.frame]);
  const picture = put('image', schema.nodes.image.create({ asset: 'a.png', alt: 'Logo' }));
  assert.equal(canvasSection(state.doc, section).node.childCount, 1, 'the empty line is gone');
  assert.equal(kindOf(canvasSection(state.doc, section), frameOfBlock(state.doc, picture.block).frame), 'image');
  // The last block taken out leaves an empty line in no frame.
  state = state.apply(removeFrame(state, canvasSection(state.doc, section), picture.frame, line()));
  assert.deepEqual(frames(state, section), [shape.frame]);
});

test('pages are added after one and taken out with what is on them', () => {
  let state = two();
  const s = () => canvasSection(state.doc, 'c');
  assert.equal(removePage(state, s(), 0, line()), null, 'the only page of the report');
  state = state.apply(addPage(state, s(), 0));
  state = state.apply(addFrame(state, s(), 1, 'text', { x: 0, y: 0, w: 300, h: 200 }, para('Back'), waits).tr);
  assert.equal(frames(state).length, 2);
  state = state.apply(removePage(state, s(), 0, line()));
  assert.equal(frames(state).length, 1);
  assert.equal(s().node.textContent, 'Back');
  state = state.apply(state.tr.insert(0, schema.nodes.section.create({ id: 'o' }, [para('x', 'x')])));
  state = state.apply(removePage(state, s(), 0, line()));
  assert.equal(canvasSections(state.doc).length, 0);
  assert.equal(state.doc.childCount, 1);
});

test('a frame read earlier moves its blocks, and only those', () => {
  let state = two();
  const before = snapshot(state.doc);
  assert.equal(moveReading(state, canvasSection(state.doc, 'c'), 'f', -1), null);
  state = state.apply(moveReading(state, canvasSection(state.doc, 'c'), 'g', -1));
  assert.equal(state.doc.textContent, 'ThreeOneTwo');
  assert.deepEqual(frames(state), ['f:a,b dot g:c']);
  assert.deepEqual(diff(before, snapshot(state.doc)).map((c) => c.op), ['move_block']);
});

test('what belongs to flowing pages is refused', () => {
  const state = two();
  const next = state.apply(state.tr.insert(1, schema.nodes.page_break.create()));
  assert.equal(next.doc, state.doc);
  assert.equal(refused.length, 1);
});

test('with changes tracked, a frame taken out stays with its text struck out', () => {
  let state = two();
  const who = { author: 'Rana', at: '2026-12-29T10:00:00+06:00' };
  state = state.apply(tracked(removeFrame(state, canvasSection(state.doc, 'c'), 'f', line()), state, who));
  assert.deepEqual(frames(state), ['f:a,b dot g:c']);
  const add = addFrame(state, canvasSection(state.doc, 'c'), 0, 'text', { x: 1, y: 2, w: 300, h: 200 }, para('New'), waits);
  state = state.apply(tracked(add.tr, state, who));
  assert.match(frames(state)[0], new RegExp(`${add.frame}:${add.block}$`));
});

test('text that runs through several frames stays while one of them does', () => {
  const on = (id, from) => ({ ...F(id, []), content: { type: 'linked', from } });
  const canvas = { pages: [{ frames: [F('f', ['a']), on('f2', 'f'), F('g', ['b'])] }, { frames: [on('f3', 'f2')] }] };
  const start = open({ id: 'c', canvas, blocks: [P('a', 'Long'), P('b', 'Aside')] });
  const s = (state) => canvasSection(state.doc, 'c');
  const names = (state) => s(state).canvas.pages.map((q) => q.frames.map((f) => f.id));
  let state = start.apply(removeFrame(start, s(start), 'f2', line()));
  assert.deepEqual(names(state), [['f', 'g'], ['f3']]);
  assert.equal(s(state).canvas.pages[1].frames[0].content.from, 'f');
  state = state.apply(removeFrame(state, s(state), 'f', line()));
  assert.equal(state.doc.textContent, 'LongAside');
  assert.deepEqual(s(state).canvas.pages[1].frames[0].content, { type: 'blocks', blocks: ['a'] });
  state = start.apply(removePage(start, s(start), 0, line()));
  assert.equal(state.doc.textContent, 'Long');
  assert.deepEqual(names(state), [['f3']]);
});
