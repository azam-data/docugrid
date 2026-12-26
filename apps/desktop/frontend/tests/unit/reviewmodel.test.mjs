// The review pane: what a change is called, the order, and where to go next.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { describe, drawn, reviewCount, reviewItems, settledSaid, step } from '../../src/reviewmodel.js';

test('a card says what was changed', () => {
  assert.deepEqual(describe({ kind: 'inserted', text: '¶' }), { what: 'Added a paragraph break', text: '' });
  assert.deepEqual(describe({ kind: 'deleted', text: 'one¶[table]two¶' }), { what: 'Deleted', text: 'one ¶ [table]two¶' });
  assert.deepEqual(describe({ kind: 'formatted', text: 'one', looks: ['bold', '14 pt'] }), { what: 'Formatted: bold, 14 pt', text: 'one' });
});

test('changes and open comments are in the order of the text', () => {
  const changes = [{ id: 'a' }, { id: 'lost' }, { id: 'b' }];
  const comments = [{ id: '1', at: 9 }, { id: '2', at: null }, { id: '3', at: 5 }, { id: '4', at: 1, resolved: true }];
  const items = reviewItems(changes, comments, (i) => [5, null, 20][i], (c) => c.at);
  assert.deepEqual(items.map((i) => i.id), ['a', 'lost', 'comment:3', 'comment:1', 'b', 'comment:2']);
});

test('next and previous go round, and start from the cursor', () => {
  const items = [2, 6, 9].map((from) => ({ from }));
  assert.deepEqual([step(items, 1, false), step(items, 2, false), step(items, 0, true)], [2, 0, 2]);
  assert.deepEqual([0, 6, 7, 10].map((caret) => step(items, -1, false, caret)), [0, 1, 2, 0]);
  assert.deepEqual([0, 6, 7, 10].map((caret) => step(items, -1, true, caret)), [2, 0, 1, 2]);
  assert.equal(step([], -1, false, 0), -1);
});

test('a long list draws the cards round the one in use', () => {
  assert.deepEqual(drawn(3, -1), [0, 3]);
  assert.deepEqual(drawn(1000, -1), [0, 200]);
  assert.deepEqual(drawn(1000, 500), [400, 600]);
  assert.deepEqual(drawn(1000, 999), [800, 1000]);
});

test('what it says in numbers', () => {
  assert.equal(reviewCount(1, 2), '1 change, 2 comments');
  assert.equal(reviewCount(1200, 0), '1,200 changes');
  assert.equal(reviewCount(0, 0), '');
  assert.equal(settledSaid(2, false), 'Rejected 2 changes. One Undo brings them all back.');
});
