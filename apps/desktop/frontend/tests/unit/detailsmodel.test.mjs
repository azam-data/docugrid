// Unit tests for the document details window.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { detailCommands, fullDetails, keywordsFrom } from '../../src/detailsmodel.js';

test('keywords are split at commas, each once', () => {
  assert.deepEqual(keywordsFrom(' liquidity,  LCR ratio ; Liquidity,, তারল্য'), ['liquidity', 'LCR ratio', 'তারল্য']);
  assert.deepEqual(keywordsFrom(' , '), []);
});

test('only what changed is sent', () => {
  const details = fullDetails({ author: 'A', keywords: ['x', 'y'] });
  const form = { title: 'T', author: 'A', subject: '', keywords: 'x, y' };
  assert.deepEqual(detailCommands('T', details, form), []);
  assert.deepEqual(detailCommands('T', details, { ...form, title: ' ' }), [{ op: 'set_title', title: 'Untitled report' }]);
  assert.deepEqual(detailCommands('T', details, { ...form, subject: ' S ' }), [
    { op: 'set_details', details: { author: 'A', subject: 'S', keywords: ['x', 'y'] } },
  ]);
});
