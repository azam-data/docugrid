// Unit tests for the checks' own steps (spelling, grammar).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fixLabel, inOrderOf, isBeingTyped, issueUnder, missingNote, nextInBlock, ruleLabel, wordsFrom } from '../../src/proofmodel.js';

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

test('F7 goes on in a block from the caret, or from where it went last', () => {
  // The last two share a caption.
  const spots = [{ from: 5 }, { from: 12 }, null, { from: 30 }, { from: 30 }];
  const keys = ['a', 'note', 'gone', 'c', 'd'];
  const next = (from, last) => nextInBlock(spots, keys, from, last);
  assert.equal(next(0), 0);
  assert.equal(next(5), 0);
  assert.equal(next(6), 1);
  assert.equal(next(5, 'a'), 1);
  assert.equal(next(30, 'c'), 4);
  // The one shown last was fixed.
  assert.equal(next(12, 'fixed'), 1);
  // Nothing more here: the blocks after it come first.
  assert.equal(next(31), -1);
  assert.equal(next(30, 'd'), -1);
  assert.equal(nextInBlock([], [], 0), -1);
});

test('F7 goes round the end of the report', () => {
  const issue = (block, n) => ({ at: { block }, n });
  const found = [issue('a', 1), issue('c', 2), issue('c', 3)];
  assert.deepEqual(inOrderOf(['b', 'c', 'a'], found).map((i) => i.n), [2, 3, 1]);
});

test('missing dictionaries are named', () => {
  assert.equal(missingNote([]), '');
  assert.match(missingNote(['bn']), /^Bangla spelling is not checked: the dictionary is missing/);
  assert.match(missingNote(['en', 'bn', 'ar']), /^American English, Bangla and Arabic spelling are not checked: the dictionaries are/);
  assert.match(missingNote(['en-GB', 'grammar']), /^British English spelling is not checked/);
  assert.match(missingNote(['grammar']), /^The grammar check could not run/);
});

test('the dictionary box holds one word on each line', () => {
  assert.deepEqual(wordsFrom(' taka\r\n\n তারল্যতা \n'), ['taka', 'তারল্যতা']);
});

test('grammar rules and fixes are put in words', () => {
  assert.equal(ruleLabel('RepeatedWords'), 'Repeated words');
  assert.equal(ruleLabel('AnA'), 'An a');
  assert.equal(fixLabel('the'), 'the');
  assert.equal(fixLabel(''), 'Take it out');
});
