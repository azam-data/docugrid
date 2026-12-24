// Phase WP: Page design between the window's form and the app core.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { designFromForm, formFromDesign, sameEverywhere } from '../../src/pagedesignmodel.js';
import { behindBoxes } from '../../src/pagelook.js';

const none = {
  watermark: { color: '#9AA4AE', opacity_percent: 18 },
  background: {},
  border: { edges: [], style: 'solid', width_pt: 1, color: '#0B3D6B', distance_mm: 10 },
};
const full = {
  watermark: { text: 'DRAFT', color: '#AA0000', opacity_percent: 30, size_pt: 90, straight: true },
  background: {
    color: '#F4F7FA',
    picture: { asset: 'a.jpg', opacity_percent: 40 },
    band: { edge: 'left', width_mm: 12.5, color: '#0B3D6B' },
  },
  border: { edges: ['top', 'bottom'], style: 'double', width_pt: 0.75, color: '#112233', distance_mm: 8 },
};

test('a page’s design goes to the form and back unchanged', () => {
  assert.deepEqual(designFromForm(formFromDesign(full)).design, full);
  const logo = { ...full, watermark: { color: '#9AA4AE', opacity_percent: 18, picture: { asset: 'b.png', width_percent: 50 } } };
  assert.deepEqual(designFromForm(formFromDesign(logo)).design, logo);
  const { design } = designFromForm(formFromDesign(none));
  assert.deepEqual(design, { watermark: { text: '' }, background: {}, border: { edges: [] } });
});

test('values the file would refuse are refused here', () => {
  const form = formFromDesign(full);
  const refused = (change) => designFromForm({ ...form, ...change }).error;
  assert.match(refused({ text: ' ' }), /words/);
  assert.match(refused({ size: 10 }), /12 to 300/);
  assert.match(refused({ strength: NaN }), /0 to 100/);
  assert.match(refused({ mark: 'picture' }), /picture/);
  assert.match(refused({ bandwidth: 0 }), /1 to 300/);
  assert.match(refused({ top: false, bottom: false }), /one side/);
  assert.match(refused({ thickness: 7 }), /0.25 to 6/);
  assert.match(refused({ distance: 2 }), /3 to 40/);
  assert.equal(refused({}), undefined);
});

test('a part is on every page only when all have the same one', () => {
  const plain = { ...none, watermark: full.watermark };
  assert.deepEqual(sameEverywhere([full, plain]), { watermark: true, background: false, border: false });
  assert.deepEqual(sameEverywhere([none, none]), { watermark: false, background: false, border: false });
});

test('the classic editor’s sheet draws the design of an odd page', () => {
  const margins = { top: 25, bottom: 22, left: 30, right: 15 };
  const look = {
    ...full,
    width_mm: 210,
    height_mm: 297,
    // Bound at the right: the bound edge is an odd page's right one.
    mirror_margins: true,
    margins: { ...margins, left: 15, right: 40 },
    setup: { margins, binding: { width_mm: 10, side: 'right' } },
  };
  look.border = { ...full.border, edges: ['left', 'right'] };
  const boxes = behindBoxes(look);
  assert.deepEqual(boxes.map((b) => b.kind), ['fill', 'photo', 'band', 'border']);
  const { band, border } = Object.fromEntries(boxes.map((b) => [b.kind, b.style]));
  assert.equal(band.left, 'auto');
  assert.equal(band.width, '12.5mm');
  assert.deepEqual([border.left, border.right, border.top], ['8mm', '18mm', '0']);
  assert.equal(border.borderLeft, '2.25pt double #112233');
  assert.equal(border.borderTop, '0');
});
