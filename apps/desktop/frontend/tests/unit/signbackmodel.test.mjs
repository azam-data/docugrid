import test from 'node:test';
import assert from 'node:assert/strict';
import { allTicked, linedUpText, offers, ticksNeeded } from '../../src/signbackmodel.js';

const marks = { lined_up_by: 'marks', marks_found: 3, tamper: false };
const print = { lined_up_by: 'content', marks_found: 0, tamper: true };

test('a content check never speaks of marks', () => {
  assert.equal(linedUpText(marks), '3 of 4 marks');
  assert.equal(linedUpText(print), 'lined up by its print');
});

test('saving needs a tick for each thing to look at', () => {
  assert.deepEqual(ticksNeeded([marks], { digital_signatures: 0 }), { findings: false, weaker: false, signature: false });
  const needed = ticksNeeded([marks, print], { digital_signatures: 1 });
  assert.deepEqual(needed, { findings: true, weaker: true, signature: true });
  assert.equal(allTicked(needed, { findings: true, weaker: false, signature: true }), false);
  assert.equal(allTicked(needed, { findings: true, weaker: true, signature: true }), true);
});

test('a refused scan is offered another way, without picking it again', () => {
  assert.deepEqual(offers({ message: 'no' }, null), []);
  assert.deepEqual(offers({ alike_pages: [3, 4] }, null), [
    { text: 'Page 3', args: { page: 3, again: true } },
    { text: 'Page 4', args: { page: 4, again: true } },
  ]);
  assert.deepEqual(offers({ line_up: 'content' }, null)[0].args, { line_up: 'content', again: true });
  assert.deepEqual(offers({ line_up: 'content' }, 2)[0].args, { line_up: 'content', again: true, page: 2 });
});
