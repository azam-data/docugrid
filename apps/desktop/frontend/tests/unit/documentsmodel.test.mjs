// Unit tests for the Documents panel's moves and names.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { dropPlace, fileTitle, freeGroupName, stepPlace } from '../../src/documentsmodel.js';

const group = (name, ...ids) => ({ name, documents: ids.map((id) => ({ id, name: id, open: false })) });
const groups = [group('Reports', 'a', 'b', 'c'), group('Empty'), group('Memos', 'd')];

test('a step goes through a group, then into the next one', () => {
  assert.deepEqual(stepPlace(groups, 'a', 1), { group: 'Reports', at: 1 });
  assert.deepEqual(stepPlace(groups, 'c', 1), { group: 'Empty', at: 0 });
  assert.deepEqual(stepPlace(groups, 'd', -1), { group: 'Empty', at: 0 });
  assert.equal(stepPlace(groups, 'a', -1), null);
  assert.equal(stepPlace(groups, 'd', 1), null);
});

test('a dropped document takes the place shown, counted without itself', () => {
  assert.deepEqual(dropPlace(groups, 'a', 'c', false), { group: 'Reports', at: 1 });
  assert.deepEqual(dropPlace(groups, 'a', 'c', true), { group: 'Reports', at: 2 });
  assert.deepEqual(dropPlace(groups, 'c', 'a', false), { group: 'Reports', at: 0 });
  assert.deepEqual(dropPlace(groups, 'a', 'd', true), { group: 'Memos', at: 1 });
  // Where it is already.
  assert.equal(dropPlace(groups, 'a', 'b', false), null);
  assert.equal(dropPlace(groups, 'b', 'a', true), null);
  assert.equal(dropPlace(groups, 'a', 'a', true), null);
});

test('a new group gets a free name, and the top bar names the open document of several', () => {
  assert.equal(freeGroupName(groups), 'New group');
  assert.equal(freeGroupName([group('new group'), group('New group 2')]), 'New group 3');
  assert.equal(fileTitle({ file_name: 'q4.dgd', documents: 1, document_name: 'Q4' }), 'q4.dgd');
  assert.equal(fileTitle({ file_name: null, documents: 2, document_name: 'Memo' }), 'Not saved yet › Memo');
});
