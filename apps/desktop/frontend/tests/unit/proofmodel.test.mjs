// Unit tests for the checks' own steps (spelling).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { isBeingTyped, issueUnder, missingNote, nextIssueIndex, wordsFrom } from '../../src/proofmodel.js';

test('a right-click finds the issue it is on', () => {
  const issues = ['a', 'b'];
  const box = (mark, page, left, right) => ({ mark, at: { page, left, right, top: 100, bottom: 112 } });
  // The second issue runs over a line end: two boxes.
  const marks = [box(0, 0, 50, 90), box(1, 0, 200, 240), box(1, 1, 50, 60)];
  assert.equal(issueUnder(issues, marks, { page: 0, x: 60, y: 113 }), 'a');
  assert.equal(issueUnder(issues, marks, { page: 1, x: 55, y: 105 }), 'b');
  assert.equal(issueUnder(issues, marks, { page: 1, x: 70, y: 105 }), null);
  assert.equal(issueUnder(issues, marks, { page: 0, x: 60, y: 130 }), null);
});

test('the word being typed waits for its underline', () => {
  const issue = { at: { block: 'p', slot: { item: [1] }, start: 4, end: 9 } };
  const caret = { block: 'p', slot: { item: [1] }, offset: 9 };
  assert.ok(isBeingTyped(issue, caret));
  assert.ok(!isBeingTyped(issue, null));
  assert.ok(!isBeingTyped(issue, { ...caret, offset: 10 }));
  assert.ok(!isBeingTyped(issue, { ...caret, slot: { item: [2] } }));
  assert.ok(!isBeingTyped({ at: { ...issue.at, footnote: 3 } }, caret));
});

test('F7 goes on from the caret, or from where it went last', () => {
  // The last two share a caption.
  const spots = [{ from: 5 }, { from: 12 }, { from: 30 }, { from: 30 }];
  const keys = ['a', 'note', 'c', 'd'];
  const next = (caret, last) => nextIssueIndex(spots, keys, caret, last);
  assert.equal(next(0, null), 0);
  assert.equal(next(5, null), 0);
  assert.equal(next(5, { key: 'a', spot: 5, caret: 5 }), 1);
  assert.equal(next(5, { key: 'note', spot: 12, caret: 5 }), 2);
  assert.equal(next(30, { key: 'c', spot: 30, caret: 30 }), 3);
  assert.equal(next(30, { key: 'd', spot: 30, caret: 30 }), 0);
  // The one shown last was fixed, or the caret was moved.
  assert.equal(next(5, { key: 'gone', spot: 12, caret: 5 }), 1);
  assert.equal(next(6, { key: 'c', spot: 30, caret: 30 }), 1);
});

test('missing dictionaries are named', () => {
  assert.equal(missingNote([]), '');
  assert.match(missingNote(['bn']), /^Bangla spelling is not checked: the dictionary is missing/);
  assert.match(missingNote(['en', 'bn', 'ar']), /^English, Bangla and Arabic spelling are not checked: the dictionaries are/);
});

test('the dictionary box holds one word on each line', () => {
  assert.deepEqual(wordsFrom(' taka\r\n\n তারল্যতা \n'), ['taka', 'তারল্যতা']);
});
