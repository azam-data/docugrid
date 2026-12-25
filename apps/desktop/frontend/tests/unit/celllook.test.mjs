import test from 'node:test';
import assert from 'node:assert/strict';
import { edgesAt, edgeCss } from '../../src/celllook.js';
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
