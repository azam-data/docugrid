import { test } from 'node:test';
import assert from 'node:assert/strict';
import { clashes, drawnRect, fitBlocks, frameAt, headOf, moveInReading, moveLayer, nudge, overlapping, readingOrder, snapLines, snapMove, snapResize, usualRect } from '../../src/canvasmodel.js';

const page = { w: 2100, h: 2970 }; // A4 in tenths of a mm

test('snap lines are the page edges and middle, margins and other frames', () => {
  const lines = snapLines('x', page, [{ x: 300, y: 0, w: 400, h: 100 }], { left: 200, right: 200, top: 0, bottom: 0 });
  assert.deepEqual(lines, [0, 200, 300, 500, 700, 1050, 1900, 2100]);
});

test('a moved frame snaps an edge or its middle to the nearest line', () => {
  const others = [{ x: 1000, y: 500, w: 600, h: 300 }];
  // Left edge 1012 is 12 from the other frame's left edge.
  const { rect, guides } = snapMove({ x: 1012, y: 1234, w: 300, h: 200 }, { page, others });
  assert.equal(rect.x, 1000);
  assert.deepEqual(guides, [{ axis: 'x', at: 1000 }]);
  // Nothing near on y: to the 5 mm grid.
  assert.equal(rect.y, 1250);
  // Centred on the page: middle 1055 is 5 from 1050.
  assert.equal(snapMove({ x: 905, y: 0, w: 300, h: 100 }, { page }).rect.x, 900);
});

test('Alt moves freely', () => {
  const { rect, guides } = snapMove({ x: 1012.4, y: 1234, w: 300, h: 200 }, { page, free: true });
  assert.deepEqual(rect, { x: 1012, y: 1234, w: 300, h: 200 });
  assert.deepEqual(guides, []);
});

test('resizing snaps only the moving edges and keeps the smallest side', () => {
  const r = { x: 100, y: 100, w: 500, h: 500 };
  assert.deepEqual(snapResize({ ...r, w: 1958 }, 'e', { page }).rect, { x: 100, y: 100, w: 1950, h: 500 });
  assert.deepEqual(snapResize({ x: 2000, y: 100, w: -100, h: 500 }, 'e', { page }).rect.w, 20);
  const nw = snapResize({ x: 47, y: 52, w: 553, h: 548 }, 'nw', { page }).rect;
  assert.deepEqual(nw, { x: 50, y: 50, w: 550, h: 550 });
});

test('a kept ratio follows the side that moved most', () => {
  const start = { x: 0, y: 0, w: 400, h: 200 };
  const { rect } = snapResize({ x: 0, y: 0, w: 800, h: 250 }, 'se', { page, keepRatio: true, start, free: true });
  assert.deepEqual(rect, { x: 0, y: 0, w: 800, h: 400 });
  const n = snapResize({ x: 0, y: -100, w: 400, h: 300 }, 'n', { page, keepRatio: true, start, free: true }).rect;
  assert.equal(n.w, 600);
});

test('layers move to the front, the back, or one step', () => {
  const f = ['a', 'b', 'c', 'd'];
  assert.deepEqual(moveLayer(f, 1, 'front'), ['a', 'c', 'd', 'b']);
  assert.deepEqual(moveLayer(f, 2, 'back'), ['c', 'a', 'b', 'd']);
  assert.deepEqual(moveLayer(f, 1, 'forward'), ['a', 'c', 'b', 'd']);
  assert.deepEqual(moveLayer(f, 0, 'backward'), f);
  assert.throws(() => moveLayer(f, 0, 'up'));
});

const frame = (id, blocks, x = 0) => ({ id, rect: { x, y: 0, w: 100, h: 100 }, content: blocks ? { type: 'blocks', blocks } : { type: 'shape', shape: 'rectangle' } });
const canvas = { pages: [{ frames: [frame('back', ['b3']), frame('band', null), frame('title', ['b1', 'b2'], 50)] }, { frames: [frame('end', ['b4'])] }] };
const blocks = ['b1', 'b2', 'b3', 'b4'];

test('the reading order follows the blocks, across pages, without shapes', () => {
  assert.deepEqual(readingOrder(canvas, blocks).map((o) => `${o.page}:${o.frame.id}`), ['0:title', '0:back', '1:end']);
});

test('moving a frame in the reading order moves its run of blocks', () => {
  assert.deepEqual(moveInReading(canvas, blocks, 'back', -1), ['b3', 'b1', 'b2', 'b4']);
  assert.deepEqual(moveInReading(canvas, blocks, 'title', 1), ['b3', 'b1', 'b2', 'b4']);
  assert.equal(moveInReading(canvas, blocks, 'title', -1), blocks);
  assert.equal(moveInReading(canvas, blocks, 'nope', 1), blocks);
});

test('overlapping frames are found on their own page', () => {
  assert.deepEqual(overlapping(canvas, 'title').map((f) => f.id), ['back', 'band']);
  assert.deepEqual(overlapping(canvas, 'end'), []);
});

const F = (id, blocks, rect, more = {}) => ({ id, rect, ...more, content: { type: 'blocks', blocks } });
const S = (id, shape, rect, more = {}) => ({ id, rect, ...more, content: { type: 'shape', shape } });

test('blocks in no frame go with the block before them, else the one after', () => {
  const at = { x: 0, y: 0, w: 100, h: 100 };
  const canvas = { pages: [{ frames: [F('f', ['a'], at), S('s', 'line', at)] }, { frames: [F('g', ['b'], at)] }] };
  const fit = (ids, more = {}) => fitBlocks(canvas, ids, { spare: (blocks) => F('new', blocks, at), ...more }).pages.map((p) => p.frames.map((f) => `${f.id}${f.content.blocks ? `:${f.content.blocks}` : ''}`).join(' '));
  assert.equal(fitBlocks(canvas, ['a', 'b'], {}), canvas, 'nothing to do');
  assert.deepEqual(fit(['x', 'a', 'y', 'b', 'z']), ['f:x,a,y s', 'g:b,z']);
  assert.deepEqual(fit(['b']), ['s', 'g:b']);
  assert.deepEqual(fit(['x']), ['s new:x', '']);
  assert.deepEqual(fit(['x'], { waits: () => true }), ['s', '']);
});

test('clashes: overlapping frames whose layers disagree with the reading order', () => {
  const at = (x) => ({ x, y: 0, w: 100, h: 100 });
  // Read a then b, but a lies in front.
  assert.deepEqual(clashes([F('fb', ['b'], at(50)), F('fa', ['a'], at(0))], ['a', 'b']), [{ under: 'fa', over: 'fb' }]);
  assert.deepEqual(clashes([F('fb', ['b'], at(200)), F('fa', ['a'], at(0))], ['a', 'b']), []);
  // A band between two texts, with the text below it read later.
  const band = S('band', 'rectangle', { x: 0, y: 0, w: 400, h: 100 });
  assert.deepEqual(clashes([F('fb', ['b'], at(200)), band, F('fa', ['a'], at(0))], ['a', 'b']), [{ under: 'band', over: 'fa' }]);
  assert.deepEqual(clashes([F('fa', ['a'], at(0)), band, F('fb', ['b'], at(200))], ['a', 'b']), []);
});

test('a click finds the frame in front, its border before its text', () => {
  const back = S('back', 'rectangle', { x: 0, y: 0, w: 1000, h: 1000 }, { fill: '#FFFFFF' });
  const text = F('text', ['a'], { x: 100, y: 100, w: 400, h: 400 });
  const ring = S('ring', 'ellipse', { x: 50, y: 50, w: 600, h: 600 });
  const hit = (x, y) => {
    const at = frameAt([back, text, ring], { x, y }, 15);
    return at && `${at.frame.id} ${at.part}`;
  };
  assert.equal(hit(300, 300), 'text inside', 'through the open ring');
  assert.equal(hit(105, 300), 'text edge');
  assert.equal(hit(55, 300), 'ring edge');
  assert.equal(hit(900, 900), 'back edge');
  assert.equal(hit(1100, 300), null);
  const rule = S('rule', 'line', { x: 0, y: 0, w: 1000, h: 1000 });
  assert.equal(frameAt([rule], { x: 500, y: 505 }, 15).part, 'edge');
  assert.equal(frameAt([rule], { x: 500, y: 700 }, 15), null);
});

test('a frame is drawn from any corner; lines may be flat', () => {
  const o = { page };
  assert.deepEqual(drawnRect({ x: 512, y: 508 }, { x: 912, y: 706 }, o).rect, { x: 500, y: 500, w: 400, h: 200 });
  assert.deepEqual(drawnRect({ x: 912, y: 706 }, { x: 512, y: 508 }, o).rect, { x: 500, y: 500, w: 400, h: 200 });
  const square = drawnRect({ x: 500, y: 500 }, { x: 900, y: 600 }, { ...o, keepRatio: true }).rect;
  assert.deepEqual([square.w, square.h], [400, 400]);
  assert.deepEqual(drawnRect({ x: 500, y: 500 }, { x: 900, y: 504 }, o, true).rect, { x: 500, y: 500, w: 400, h: 0 });
  assert.deepEqual(drawnRect({ x: 500, y: 500 }, { x: 520, y: 900 }, { ...o, keepRatio: true }, true).rect, { x: 500, y: 500, w: 0, h: 400 });
});

test('usual sizes fit the page and keep a picture’s shape', () => {
  assert.deepEqual(usualRect('image', page, { ratio: 2 }), { x: 650, y: 1285, w: 800, h: 400 });
  const tall = usualRect('image', page, { ratio: 0.1 });
  assert.ok(tall.h <= 2673 && Math.abs(tall.w / tall.h - 0.1) < 0.01);
  assert.deepEqual(usualRect('line', page, { at: { x: 10, y: 20 } }), { x: 10, y: 20, w: 800, h: 0 });
  assert.deepEqual(nudge({ key: 'ArrowLeft', shiftKey: true }), { x: -50, y: 0 });
  assert.equal(nudge({ key: 'a' }), null);
});

test('linked frames are read with the frame their text begins in, and go with it', () => {
  const rect = { x: 0, y: 0, w: 100, h: 100 };
  const on = (id, from) => ({ id, rect, content: { type: 'linked', from } });
  const holds = (id, ...blocks) => ({ id, rect, content: { type: 'blocks', blocks } });
  const canvas = { pages: [{ frames: [on('a2', 'a1'), holds('a1', 'x'), holds('b', 'y')] }, { frames: [on('a3', 'a2')] }] };
  assert.equal(headOf(canvas, canvas.pages[1].frames[0]).head.id, 'a1');
  assert.equal(headOf(canvas, canvas.pages[1].frames[0]).links, 2);
  // a2 is in the back, and drawn over a1, which is read first.
  assert.deepEqual(clashes(canvas.pages[0].frames, ['x', 'y'], canvas), [{ under: 'a1', over: 'a2' }]);
  assert.equal(fitBlocks(canvas, ['x', 'y'], {}), canvas);
  const left = fitBlocks(canvas, ['y'], {});
  assert.deepEqual(left.pages.map((q) => q.frames.map((f) => f.id)), [['b'], []]);
});
