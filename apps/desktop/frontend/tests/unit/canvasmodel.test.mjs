import { test } from 'node:test';
import assert from 'node:assert/strict';
import { moveInReading, moveLayer, overlapping, readingOrder, snapLines, snapMove, snapResize } from '../../src/canvasmodel.js';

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
