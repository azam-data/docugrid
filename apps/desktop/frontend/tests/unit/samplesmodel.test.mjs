// The bar about a template's sample figures.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { samplesText } from '../../src/samplesmodel.js';

test('the bar names the tables with sample figures, a few at most', () => {
  assert.match(samplesText(['Deposits']), /^The figures in Deposits are/);
  assert.match(samplesText(['Deposits', 'Loans']), /in Deposits and Loans are/);
  assert.match(samplesText(['A', 'B', 'C']), /in A, B and C are/);
  assert.match(samplesText(['A', 'B', 'C', 'D']), /in A, B and 2 more tables are/);
});

test('pivot tables are refreshed, not typed over', () => {
  assert.match(samplesText(['Deposits'], ['ByRegion']), /over them, then click Refresh All Data;/);
  assert.match(samplesText([], ['ByRegion']), /^ByRegion still shows .* work it out again\.$/);
});
