// Unit tests for how recent reports read.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { whenLabel } from '../../src/recentmodel.js';

test('today, yesterday, then the date', () => {
  const now = new Date(2026, 11, 23, 0, 10).getTime();
  const at = (...parts) => whenLabel(new Date(...parts).getTime(), now);
  assert.equal(at(2026, 11, 23, 0, 5), 'Today, 00:05');
  assert.equal(at(2026, 11, 22, 23, 59), 'Yesterday, 23:59');
  assert.equal(at(2026, 11, 21, 23, 59), '21 Dec 2026');
  assert.equal(at(2025, 0, 3, 9, 0), '3 Jan 2025');
});
