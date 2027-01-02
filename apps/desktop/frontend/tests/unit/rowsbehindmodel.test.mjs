import assert from 'node:assert/strict';
import test from 'node:test';
import { NUMBERS, rowsSaid } from '../../src/rowsbehindmodel.js';

test('the window says how many rows there are and which are shown', () => {
  const rows = (n) => Array.from({ length: n }, () => ['a']);
  assert.equal(rowsSaid({ table: 'Loans', offset: 0, rows: rows(1), total: 1 }), '1 row of Loans, to look at only.');
  assert.equal(rowsSaid({ table: 'Loans', offset: 0, rows: [], total: 0 }), 'No rows of Loans are behind this figure.');
  assert.equal(
    rowsSaid({ table: 'Loans', offset: 1100, rows: rows(100), total: 12345 }),
    '12,345 rows of Loans, to look at only. Rows 1,101 to 1,200 are shown. The figure counts all of them.',
  );
});

test('numbers are told by the type of their column', () => {
  assert.ok(['BIGINT', 'DOUBLE', 'DECIMAL(18,2)'].every((t) => NUMBERS.test(t)));
  assert.ok(!NUMBERS.test('VARCHAR') && !NUMBERS.test('DATE'));
});
