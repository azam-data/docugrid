// Unit tests for find and replace's own steps and the status bar's words.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { afterReplace, countLabels, firstFrom, foundLabel, leftNote, stepFrom } from '../../src/findmodel.js';

test('a search goes on from the caret and round the end', () => {
  const spots = [{ from: 5 }, null, { from: 20 }];
  assert.equal(firstFrom(spots, 0), 0);
  assert.equal(firstFrom(spots, 6), 2);
  assert.equal(firstFrom(spots, 21), 0);
  assert.equal(firstFrom([], 0), -1);
  assert.equal(stepFrom(2, 3, false), 0);
  assert.equal(stepFrom(0, 3, true), 2);
  assert.equal(stepFrom(-1, 3, false), 0);
  assert.equal(stepFrom(-1, 3, true), 2);
  assert.equal(stepFrom(0, 0, false), -1);
});

test('after a replace, matches in the new text are passed by', () => {
  const at = (block, start, more = {}) => ({ block, slot: 'body', start, end: start + 1, ...more });
  // "a a" with its first a made "aa": the next is the last a.
  assert.equal(afterReplace([at('b', 0), at('b', 1), at('b', 3)], 0, at('b', 0), 'aa'), 2);
  // Gone for good: the next one takes its number.
  assert.equal(afterReplace([at('b', 2), at('c', 0)], 0, at('b', 0), 'x'), 0);
  assert.equal(afterReplace([at('b', 0)], 1, at('c', 4), 'x'), 0, 'round the end');
  assert.equal(afterReplace([at('b', 0, { footnote: 3 })], 0, at('b', 0), 'long'), 0, 'another text');
  assert.equal(afterReplace([], 0, at('b', 0), 'x'), -1);
});

test('counts in words', () => {
  assert.equal(foundLabel(2, 17), '3 of 17');
  assert.equal(foundLabel(-1, 1), '1 match');
  assert.equal(foundLabel(-1, 0), 'No matches');
  assert.equal(foundLabel(0, 48210), '1 of 48,210');
  const left = { live_values: 2, equations: 1, table_cells: 5, titles: 0 };
  assert.equal(leftNote(left), 'Also in 2 live values, 5 table cells and 1 equation, which Replace leaves alone.');
  assert.equal(leftNote({ titles: 1 }), 'Also in 1 title, header or footer, which Replace leaves alone.');
  assert.equal(leftNote({}), '');
  const all = { words: 2345, characters: 14000 };
  assert.deepEqual(countLabels(1, all, null), { pages: '1 page', words: '2,345 words', characters: '14,000 characters' });
  assert.deepEqual(countLabels(0, all, { words: 1, characters: 6 }), { pages: '', words: '1 of 2,345 words', characters: '6 of 14,000 characters' });
  assert.deepEqual(countLabels(0, null, null), { pages: '', words: '', characters: '' });
});
