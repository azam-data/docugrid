import test from 'node:test';
import assert from 'node:assert/strict';
import { barColor, changeSaid } from '../../src/changesmodel.js';

test('a bar has the colour of its one author', () => {
  assert.equal(barColor([{ author: 'Rana' }, { author: 'Rana' }]), 'Rana');
  assert.equal(barColor([{ author: 'Rana' }, { author: 'Asha' }]), null);
  assert.equal(barColor([]), null);
});

test('a change in words', () => {
  const at = new Date(2026, 11, 26, 21, 5);
  assert.equal(changeSaid({ kind: 'deleted', author: 'Rana', at: at.toISOString() }, at), 'Taken out by Rana, 21:05');
});
