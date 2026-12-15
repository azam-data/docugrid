import { test } from 'node:test';
import assert from 'node:assert/strict';
import { runEnd, unitsFor, planMove, shortText } from '../../src/outlinemodel.js';

// Levels: 0 = not a heading, 1..3 = heading level.
const doc = [0, 1, 0, 0, 2, 0, 1, 0];

/** Applies a plan to lists of names, as the editor does. */
function apply(sections, plan) {
  const out = sections.map((s) => [...s]);
  const run = out[plan.from.section].splice(plan.from.start, plan.from.end - plan.from.start);
  out[plan.to.section].splice(plan.to.index, 0, ...run);
  return out;
}

test('a heading runs to the next heading of its level or higher', () => {
  assert.equal(runEnd(doc, 0), 1);
  assert.equal(runEnd(doc, 1), 6);
  assert.equal(runEnd(doc, 4), 6);
  assert.equal(runEnd(doc, 6), 8);
  assert.deepEqual(unitsFor(doc, 1), [
    [0, 1],
    [1, 6],
    [6, 8],
  ]);
  assert.deepEqual(unitsFor(doc, 2), [
    [0, 1],
    [1, 2],
    [2, 3],
    [3, 4],
    [4, 6],
    [6, 7],
    [7, 8],
  ]);
});

test('a plain block steps one block, a heading steps one heading run', () => {
  const names = [['p0', 'H1a', 'p2', 'p3', 'H2', 'p5', 'H1b', 'p7']];
  const levels = [doc];
  assert.deepEqual(apply(names, planMove(levels, 0, 2, -1)), [['p0', 'p2', 'H1a', 'p3', 'H2', 'p5', 'H1b', 'p7']]);
  assert.deepEqual(apply(names, planMove(levels, 0, 3, 1)), [['p0', 'H1a', 'p2', 'H2', 'p3', 'p5', 'H1b', 'p7']]);
  // Heading 1 down: past the next chapter with its content.
  assert.deepEqual(apply(names, planMove(levels, 0, 1, 1)), [['p0', 'H1b', 'p7', 'H1a', 'p2', 'p3', 'H2', 'p5']]);
  // The second chapter up: back above the first one, not above one block.
  assert.deepEqual(apply(names, planMove(levels, 0, 6, -1)), [['p0', 'H1b', 'p7', 'H1a', 'p2', 'p3', 'H2', 'p5']]);
  // The first chapter up: past the lone block above it.
  assert.deepEqual(apply(names, planMove(levels, 0, 1, -1)), [['H1a', 'p2', 'p3', 'H2', 'p5', 'p0', 'H1b', 'p7']]);
  // Heading 2 up: one block at a time, taking its own text along.
  assert.deepEqual(apply(names, planMove(levels, 0, 4, -1)), [['p0', 'H1a', 'p2', 'H2', 'p5', 'p3', 'H1b', 'p7']]);
  // Heading 2 down: past the next chapter heading alone, into that chapter.
  assert.deepEqual(apply(names, planMove(levels, 0, 4, 1)), [['p0', 'H1a', 'p2', 'p3', 'H1b', 'H2', 'p5', 'p7']]);
});

test('at a section edge the block moves to the next section', () => {
  const names = [['a', 'b'], ['c']];
  const levels = [
    [0, 0],
    [0],
  ];
  assert.deepEqual(apply(names, planMove(levels, 0, 1, 1)), [['a'], ['b', 'c']]);
  assert.match(planMove(levels, 0, 0, -1).error, /top of the report/);
  assert.match(planMove(levels, 1, 0, -1).error, /at least one block/);
  assert.deepEqual(apply(names, planMove(levels, 0, 0, 1)), [['b', 'a'], ['c']]);
  assert.match(planMove(levels, 1, 0, 1).error, /end of the report/);
});

test('outline rows show the first 40 characters', () => {
  assert.equal(shortText('  Hello\n  world  '), 'Hello world');
  assert.equal(shortText('x'.repeat(50)).length, 40);
});
