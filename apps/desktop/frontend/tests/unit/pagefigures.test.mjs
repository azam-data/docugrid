import test from 'node:test';
import assert from 'node:assert/strict';
import { figureAt, columnWidthPt, draggedWidth, widthPercent, chartWidthFor, ZOOMS, zoomStep, zoomKey, picturesOf, equationAt } from '../../src/pagemath.js';

const fig = { block: 'b1', page: 0, left: 100, top: 200, right: 300, bottom: 350 };

test('a click on a picture picks it, with some room for its handles', () => {
  assert.equal(figureAt([fig], { x: 150, y: 250 }), fig);
  assert.equal(figureAt([fig], { x: 303, y: 250 }), null);
  assert.equal(figureAt([fig], { x: 303, y: 250 }, 5), fig);
  assert.equal(figureAt([], { x: 150, y: 250 }), null);
});

test('a picture width is a percent of the column, 10 to 100', () => {
  const look = { width_mm: 210, margins: { left: 20, right: 20, top: 25, bottom: 25 }, columns: 1 };
  const col = columnWidthPt(look);
  assert.ok(Math.abs(col - (170 * 72) / 25.4) < 1e-9);
  assert.equal(columnWidthPt({ ...look, columns: 2 }), col / 2);
  assert.equal(widthPercent(col / 2, col), 50);
  assert.equal(widthPercent(col * 3, col), 100);
  assert.equal(widthPercent(1, col), 10);
  assert.equal(widthPercent(50, 0), 100);
});

test('a centred picture grows on both sides by what a handle moved', () => {
  assert.equal(draggedWidth(200, 'se', 10), 220);
  assert.equal(draggedWidth(200, 'e', -10), 180);
  assert.equal(draggedWidth(200, 'nw', -10), 220);
  assert.equal(draggedWidth(200, 'w', 10), 180);
  assert.equal(draggedWidth(200, 'e', -500), 1);
});

test('a chart dragged narrow becomes half width', () => {
  assert.equal(chartWidthFor(50, 'full_margin'), 'half');
  assert.equal(chartWidthFor(90, 'half'), 'full_margin');
  assert.equal(chartWidthFor(90, 'auto_landscape'), 'auto_landscape');
});

test('zoom steps through its levels and stops at the ends', () => {
  assert.equal(zoomStep(1, 1), 1.1);
  assert.equal(zoomStep(1, -1), 0.9);
  assert.equal(zoomStep(1.2, 1), 1.25);
  assert.equal(zoomStep(ZOOMS[ZOOMS.length - 1], 1), ZOOMS[ZOOMS.length - 1]);
  assert.equal(zoomStep(ZOOMS[0], -1), ZOOMS[0]);
  assert.equal(zoomKey({ ctrlKey: true, key: '+', code: 'NumpadAdd' }), 'in');
  assert.equal(zoomKey({ ctrlKey: true, key: '-' }), 'out');
  assert.equal(zoomKey({ ctrlKey: true, key: '0' }), 'reset');
  assert.equal(zoomKey({ ctrlKey: true, key: '=', code: 'Equal' }), null);
  assert.equal(zoomKey({ ctrlKey: true, altKey: true, key: '+', code: 'NumpadAdd' }), null);
});

test('display equations are found across their column and are not pictures', () => {
  const pic = { block: 'pic', page: 0, left: 100, top: 100, right: 300, bottom: 200 };
  const eq = { block: 'eq', page: 0, left: 72, top: 220, right: 72, bottom: 260, equation: true };
  assert.deepEqual(picturesOf([pic, eq]), [pic]);
  const column = (id) => (id === 'eq' ? 451 : 0);
  assert.equal(equationAt([pic, eq], { x: 300, y: 240 }, column).block, 'eq');
  assert.equal(equationAt([pic, eq], { x: 530, y: 240 }, column), null);
  assert.equal(equationAt([pic, eq], { x: 150, y: 150 }, column), null);
  assert.equal(equationAt([], { x: 150, y: 150 }, column), null);
});
