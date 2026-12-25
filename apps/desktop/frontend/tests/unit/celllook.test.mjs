import test from 'node:test';
import assert from 'node:assert/strict';
import { edgesAt, edgeCss, spansIn } from '../../src/celllook.js';
import { applyStyle } from '../../src/pastestyle.js';

test('a cell shows the heavier of two lines on an edge', () => {
  const cells = [
    [{ look: { borders: { bottom: { style: 'double' }, right: { style: 'dotted' } } } }, { look: { borders: { left: { style: 'thin' } } } }],
    [{ look: { borders: { top: { style: 'thin' } } } }, {}],
  ];
  assert.equal(edgesAt(cells, 0, 0).bottom.style, 'double');
  assert.equal(edgesAt(cells, 1, 0).top.style, 'double');
  assert.equal(edgesAt(cells, 0, 0).right.style, 'thin');
  assert.equal(edgesAt(cells, 1, 1).left, null);
});

test('only checked colours and known lines reach the page', () => {
  assert.equal(edgeCss({ style: 'medium', color: '#0B3D6B' }), '2px solid #0B3D6B');
  assert.equal(edgeCss({ style: 'thin', color: 'url(x)' }), '1px solid #111827');
  assert.equal(edgeCss({ style: 'constructor' }), '');
  assert.equal(edgeCss(null), '');
});

test('borders and vertical alignment of a pasted cell', () => {
  const look = applyStyle({}, 'vertical-align:middle;border:.5pt solid windowtext;border-top:none;border-bottom:2.0pt double #C00000');
  assert.equal(look.valign, 'middle');
  assert.deepEqual(look.edges, {
    top: null,
    right: { style: 'thin' },
    bottom: { style: 'double', color: '#c00000' },
    left: { style: 'thin' },
  });
  assert.deepEqual(applyStyle({}, 'border-left:solid rgb(1, 2, 3) 1.5pt').edges, { left: { style: 'medium', color: '#010203' } });
  assert.equal(applyStyle({}, 'border-collapse:collapse;border-color:red').edges, undefined);
});

test('merged cells fall on the rows and columns of the window', () => {
  // Row 4 is hidden; the second merge starts left of the window.
  const at = spansIn({ row_numbers: [2, 3, 5], col_numbers: [3, 4], merges: [{ top: 3, left: 3, bottom: 5, right: 3 }, { top: 2, left: 1, bottom: 2, right: 4 }] });
  assert.deepEqual(at(0, 0), { rows: 1, cols: 2, row: 2, col: 1 });
  assert.equal(at(0, 1), null);
  assert.deepEqual(at(1, 0), { rows: 2, cols: 1, row: 3, col: 3 });
  assert.equal(at(2, 0), null);
  assert.deepEqual(at(2, 1), { rows: 1, cols: 1, row: 5, col: 4 });
  assert.deepEqual(spansIn({ row_numbers: [1], col_numbers: [1] })(0, 0), { rows: 1, cols: 1, row: 1, col: 1 });
});

test('a merged cell takes the lines of its far sides', () => {
  const thin = { style: 'thin' };
  const cells = [[{ look: { borders: { left: thin } } }, { look: { borders: { right: thin } } }], [{}, { look: { borders: { top: thin } } }]];
  const edges = edgesAt(cells, 0, 0, { rows: 1, cols: 2 });
  assert.deepEqual(edges, { top: null, bottom: thin, left: thin, right: thin });
});
