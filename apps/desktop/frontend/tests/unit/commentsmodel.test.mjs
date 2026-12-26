// Comments: order, times and where the cards go in the margin.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { inTextOrder, markAt, placeCards, said, stamp } from '../../src/commentsmodel.js';
import { blockToNode, nodeToBlock } from '../../src/ast.js';
import { schema } from '../../src/schema.js';

test('a comment keeps the local time with its zone', () => {
  const now = new Date(2026, 11, 26, 21, 5, 9);
  assert.match(stamp(now), /^2026-12-26T21:05:09[+-]\d\d:\d\d$/);
  assert.equal(new Date(stamp(now)).getTime(), now.getTime());
});

test('a card says when, as short as it can', () => {
  const now = new Date(2026, 11, 26, 22, 0);
  assert.equal(said(stamp(new Date(2026, 11, 26, 9, 5)), now), '09:05');
  assert.equal(said(stamp(new Date(2026, 1, 3, 9, 5)), now), '3 Feb, 09:05');
  assert.equal(said(stamp(new Date(2025, 11, 26, 9, 5)), now), '26 Dec 2025, 09:05');
  assert.equal(said('soon', now), '');
});

test('comments stand in the order of the text', () => {
  const list = ['c', 'b', 'a', 'gone'].map((id) => ({ id }));
  const at = new Map([['a', 5], ['b', 9], ['c', 9]]);
  assert.deepEqual(inTextOrder(list, at).map((c) => c.id), ['a', 'c', 'b', 'gone']);
});

test('cards never cover each other', () => {
  assert.deepEqual(placeCards([], [], 8), []);
  assert.deepEqual(placeCards([10, 20, 300], [50, 50, 50], 8), [10, 68, 300]);
  // One with no known place follows the one before.
  assert.deepEqual(placeCards([10, null], [50, 50], 8), [10, 68]);
  // The one in use stands at its words; the others make room.
  assert.deepEqual(placeCards([200, 210, 220], [50, 50, 50], 8, 1), [152, 210, 268]);
  assert.deepEqual(placeCards([10, 20, 30], [50, 50, 50], 8, 2), [0, 58, 116]);
});

test('a click finds the comment on the fewest words', () => {
  const box = (left, right) => ({ page: 0, left, right, top: 10, bottom: 20 });
  const marks = [{ mark: 0, at: box(0, 100) }, { mark: 1, at: box(40, 60) }];
  assert.equal(markAt(marks, { page: 0, x: 50, y: 15 }), 1);
  assert.equal(markAt(marks, { page: 0, x: 5, y: 15 }), 0);
  assert.equal(markAt(marks, { page: 1, x: 5, y: 15 }), -1);
});

test('words keep their comments, more than one, and typing beside them does not join', () => {
  const block = {
    id: 'p',
    content: {
      type: 'paragraph',
      style: 'normal',
      align: 'start',
      inlines: [
        { type: 'text', text: 'Net ' },
        { type: 'text', text: 'income', marks: { bold: true, comments: ['c1', 'c2'] } },
        { type: 'text', text: ' fell', marks: { comments: ['c2'] } },
      ],
    },
  };
  const node = blockToNode(block);
  assert.deepEqual(nodeToBlock(node), block);
  assert.equal(schema.marks.comment.spec.inclusive, false);
});
