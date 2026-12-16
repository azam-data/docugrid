// Unit tests for the column picker's helpers. Run with `node --test tests/unit`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { detectedType, pickedSteps, sampleValues } from '../../src/pickcols.js';

test('DuckDB types map to the step types, and others are kept as read', () => {
  assert.equal(detectedType('BIGINT'), 'whole');
  assert.equal(detectedType('UINTEGER'), 'whole');
  assert.equal(detectedType('DOUBLE'), 'number');
  assert.equal(detectedType('DECIMAL'), 'number');
  assert.equal(detectedType('VARCHAR'), 'text');
  assert.equal(detectedType('DATE'), 'date');
  assert.equal(detectedType('BOOLEAN'), 'true_false');
  assert.equal(detectedType('TIMESTAMP'), null);
  assert.equal(detectedType(''), null);
});

test('samples are different, non-empty values', () => {
  const rows = [['a'], [null], ['b'], ['a'], [''], ['c']];
  const s = sampleValues(rows, 0, 3, () => 0);
  assert.equal(s.length, 3);
  assert.deepEqual([...s].sort(), ['a', 'b', 'c']);
  assert.deepEqual(sampleValues([[null]], 0), []);
  assert.equal(sampleValues(rows, 0, 2).length, 2);
});

test('choices become drop, change type and rename steps, in that order', () => {
  const col = (name, extra) => ({ name, detected: 'text', type: 'text', keep: true, rename: '', ...extra });
  assert.deepEqual(pickedSteps([col('A'), col('B')]), []);
  assert.deepEqual(
    pickedSteps([
      col('Id', { detected: 'whole', type: 'whole', rename: 'ID' }),
      col('Junk', { keep: false, rename: 'X' }),
      col('Amount', { type: 'number' }),
      col('Qty', { type: 'number' }),
      col('Day', { detected: null, type: 'date', rename: 'Day' }),
    ]),
    [
      { op: 'drop', columns: ['Junk'] },
      { op: 'change_type', columns: ['Amount', 'Qty'], to: 'number' },
      { op: 'change_type', columns: ['Day'], to: 'date' },
      { op: 'rename', renames: [{ from: 'Id', to: 'ID' }] },
    ],
  );
});
