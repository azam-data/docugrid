import { test } from 'node:test';
import assert from 'node:assert/strict';
import { themeGrid, STANDARD, normalHex, tint, shade, withRecent, MAX_RECENT, HEX_RE } from '../../src/colors.js';

test('the theme grid has 10 colours with 5 tints and shades each', () => {
  const grid = themeGrid();
  assert.equal(grid.length, 6);
  for (const row of grid) assert.equal(row.length, 10);
  const all = grid.flat().map((c) => c.hex).concat(STANDARD.map(([hex]) => hex));
  for (const hex of all) assert.match(hex, HEX_RE);
  // White's column runs to grey; black's to lighter greys.
  assert.equal(grid[1][0].hex, shade('#FFFFFF', 0.05));
  assert.equal(grid[5][1].hex, tint('#000000', 0.05));
  assert.equal(grid[1][4].name, 'Blue, Lighter 80%');
});

test('tint and shade mix towards white and black', () => {
  assert.equal(tint('#000000', 0.5), '#808080');
  assert.equal(shade('#FFFFFF', 0.5), '#808080');
  assert.equal(tint('#1D4ED8', 0), '#1D4ED8');
});

test('colour codes are checked and written one way', () => {
  assert.equal(normalHex('#abc123'), '#ABC123');
  assert.equal(normalHex('abc'), '#AABBCC');
  assert.equal(normalHex(' #12345 '), null);
  assert.equal(normalHex('red'), null);
  assert.equal(normalHex('#12345G'), null);
});

test('recent colours put the newest first, without repeats', () => {
  let r = [];
  for (let i = 0; i < 12; i += 1) r = withRecent(r, `#0000${String(i).padStart(2, '0')}`);
  assert.equal(r.length, MAX_RECENT);
  assert.equal(r[0], '#000011');
  r = withRecent(r, '#000005');
  assert.equal(r[0], '#000005');
  assert.equal(r.filter((x) => x === '#000005').length, 1);
  assert.deepEqual(withRecent(r, 'nope'), r);
});
