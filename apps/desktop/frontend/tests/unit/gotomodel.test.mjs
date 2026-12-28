import test from 'node:test';
import assert from 'node:assert/strict';
import { goToRows, typedPage } from '../../src/gotomodel.js';

const headings = [
  { id: 'a', line: '1 Capital', page: 1 },
  { id: 'b', line: '\u20031.1 Tier 1 capital', page: 2 },
  { id: 'c', line: '2 তারল্য', page: undefined },
];
const report = { pages: 5, numbers: [1, 2, 1, 2, 3], headings };

test('a page number is read in any digits', () => {
  assert.equal(typedPage('12'), 12);
  assert.equal(typedPage(' page 3 '), 3);
  assert.equal(typedPage('p. 4'), 4);
  assert.equal(typedPage('১২'), 12);
  assert.equal(typedPage('٣'), 3);
  for (const text of ['', 'Capital', '1.1', '-2', '1234567']) assert.equal(typedPage(text), null);
});

test('with nothing typed every heading is listed, and words narrow it', () => {
  assert.deepEqual(goToRows('', report).map((r) => r.block), ['a', 'b', 'c']);
  assert.deepEqual(goToRows('CAPITAL tier', report).map((r) => r.block), ['b']);
  assert.deepEqual(goToRows('তারল্য', report).map((r) => [r.block, r.detail]), [['c', '']]);
  assert.deepEqual(goToRows('nothing', report), []);
});

test('a page number goes to the page that prints it, or to that page from the start', () => {
  assert.deepEqual(goToRows('3', report).map((r) => [r.page, r.detail]), [[4, 'as numbered, 5 of 5 from the start'], [2, 'of 5 from the start, numbered 1']]);
  assert.deepEqual(goToRows('5', report).map((r) => r.page), [4]);
  assert.deepEqual(goToRows('4', { pages: 5, numbers: [], headings: [] }), [{ label: 'Page 4', detail: 'of 5', page: 3 }]);
});

test('a page that is not there says how many there are', () => {
  assert.equal(goToRows('9', report)[0].why, 'The report has 5 pages');
  assert.equal(goToRows('0', { pages: 1, numbers: [1], headings: [] })[0].why, 'The report has 1 page');
});
