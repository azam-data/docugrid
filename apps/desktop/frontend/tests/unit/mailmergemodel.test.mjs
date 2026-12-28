// Unit tests for what Publish says and asks for in a mail merge.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { columnsLines, mergeRequest, savedFilesLine, withColumns } from '../../src/mailmergemodel.js';

const setting = (name, value) => ({ name, value: { type: 'text', value } });
const columns = [
  { name: 'Branch', fills: 'Branch', setting: setting('Branch', 'Dhaka') },
  { name: 'Balance (Tk)', fills: null, setting: setting('Balance Tk', '1,250') },
  { name: '%', fills: null, setting: null },
];

test('columns that fill a setting and those that could are named', () => {
  const lines = columnsLines(columns);
  assert.equal(lines.filled, 'Each copy has its own: Branch.');
  assert.equal(lines.missing, 'Not a setting of this document: Balance (Tk).');
  assert.match(columnsLines([columns[2]]).filled, /all the copies would be the same/);
  assert.equal(columnsLines([columns[0]]).missing, '');
});

test('the columns without a setting are added after those there are', () => {
  const own = [setting('Branch', 'Khulna')];
  assert.deepEqual(withColumns(own, columns), [own[0], columns[1].setting]);
});

test('a request names the table, and the column unless it is the first', () => {
  assert.deepEqual(mergeRequest({ table: 'Branches', nameBy: '', oneFile: false }), { table: 'Branches', name_by: null, one_file: false });
  assert.deepEqual(mergeRequest({ table: 'Branches', nameBy: 'Code', oneFile: true }), { table: 'Branches', name_by: 'Code', one_file: true });
});

test('the line after saving counts the files', () => {
  assert.equal(savedFilesLine(['L - A.pdf']), 'Saved 1 file: L - A.pdf.');
  assert.equal(savedFilesLine(['L - A.pdf', 'L - B.pdf', 'L - C.pdf']), 'Saved 3 files, from L - A.pdf to L - C.pdf.');
});
