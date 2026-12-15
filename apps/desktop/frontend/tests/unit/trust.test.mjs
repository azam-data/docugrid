// Unit tests for the Trust Banner's sentence. Run with `node --test tests/unit`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { trustBannerText } from '../../src/trust.js';

const file = (n) => ({ file_name: n, sql: null });
const view = (q) => ({ file_name: null, sql: q });

test('names one linked file', () => {
  assert.equal(trustBannerText([file('deposits.csv')]), 'This report reads 1 file from your computer (deposits.csv). Nothing is read or run until you allow it.');
});

test('counts files and saved SQL views together', () => {
  assert.equal(
    trustBannerText([file('a.csv'), file('b.csv'), view('SELECT 1')]),
    'This report reads 2 files from your computer and has 1 saved SQL view from another computer or person. Nothing is read or run until you allow them.',
  );
  assert.equal(trustBannerText([view('SELECT 1'), view('SELECT 2')]), 'This report has 2 saved SQL views from another computer or person. Nothing is read or run until you allow them.');
});
