import test from 'node:test';
import assert from 'node:assert/strict';
import { changeTitle, compareSummary, versionDetail, versionTitle } from '../../src/versionsmodel.js';

const now = new Date(2026, 11, 25, 15, 0).getTime();
const at = new Date(2026, 11, 25, 9, 5).getTime();

test('a version is called by its name, else by its time', () => {
  assert.equal(versionTitle({ at, kind: 'named', name: 'To the board' }, now), 'To the board');
  assert.equal(versionDetail({ at, kind: 'named', name: 'To the board' }, now), 'Today, 09:05');
  assert.equal(versionTitle({ at, kind: 'timed', name: '' }, now), 'Today, 09:05');
  assert.match(versionDetail({ at, kind: 'before', name: '' }, now), /before going back/);
});

test('a change says what and where', () => {
  assert.deepEqual(changeTitle({ kind: 'look', what: 'Table', under: 'Liquidity\nx' }), { title: 'Table looks different', under: 'under “Liquidity”' });
  assert.deepEqual(changeTitle({ kind: 'changed', what: 'Heading', under: 'Liquidity' }), { title: 'Heading changed', under: '' });
});

test('the summary counts what changed', () => {
  assert.equal(compareSummary({ changes: [], cells: [], more_cells: 0, theme: false }), 'Nothing changed.');
  assert.equal(compareSummary({ changes: [1], cells: [], more_cells: 0, theme: false }), 'Changed: 1 place in the report.');
  assert.equal(
    compareSummary({ changes: [1, 2], cells: [1], more_cells: 4, theme: true }),
    'Changed: 2 places in the report, 5 cells in Tables & Calc and the design (page setup, headers or fonts).',
  );
});
