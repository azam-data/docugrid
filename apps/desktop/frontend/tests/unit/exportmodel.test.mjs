// Unit tests for what the Publish workspace exports.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { MAIL_MERGE, THIS_DOCUMENT, exportChoices, groupRequest, keptChoice, printedLine } from '../../src/exportmodel.js';

const group = (name, n) => ({ name, documents: Array.from({ length: n }, (_, i) => ({ id: `${name}${i}`, name })) });
const groups = [group('Reports', 3), group('Empty', 0), group('Memos', 1)];

test('the open document comes first, then the groups that have documents', () => {
  assert.deepEqual(exportChoices(groups), [
    [THIS_DOCUMENT, 'The open document'],
    ['Reports', 'Reports (3 documents)'],
    ['Memos', 'Memos (1 document)'],
  ]);
  const choices = exportChoices(groups, true);
  assert.equal(choices[1][0], MAIL_MERGE);
  assert.equal(keptChoice(choices, 'Memos'), 'Memos');
  assert.equal(keptChoice(choices, 'Empty'), THIS_DOCUMENT);
});

test('a request names the group, and nothing for the open document', () => {
  const form = { name: 'Reports', title: ' Branch pack ', runOn: true, cover: true, contents: false };
  assert.deepEqual(groupRequest(form), { name: 'Reports', title: 'Branch pack', numbers: 'run_on', cover: true, contents: false });
  assert.deepEqual(groupRequest({ ...form, title: ' ', runOn: false }), { name: 'Reports', title: null, numbers: 'restart', cover: true, contents: false });
  for (const name of [THIS_DOCUMENT, MAIL_MERGE]) assert.equal(groupRequest({ ...form, name }), undefined);
});

test('the line after printing counts the pages sent', () => {
  assert.equal(printedLine(1, 'Office laser'), 'Sent 1 page to Office laser. The printer’s own window shows how it goes.');
  assert.match(printedLine(12, 'HP'), /^Sent 12 pages to HP\./);
});
