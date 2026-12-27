// What a change to the look is for (Phase MD): the whole file or one document.
import assert from 'node:assert/strict';
import test from 'node:test';
import { carry, firstScope, lookOf, ownStyle, ownType, scopeName, scopeNote, sharesLook } from '../../src/lookscopemodel.js';

const file = { type_look: { body_size_pt: 10.5 }, styles: {} };
const state = {
  documents: 3,
  document_name: 'October',
  type_look: { body_size_pt: 12 },
  styles: {},
  own_look: { type: { body_size_pt: 12, font: 'Lora' }, styles: { key: { text: { italic: true } } } },
  file_look: file,
};

test('a file with one document and one look has nothing to choose', () => {
  assert.equal(sharesLook({ documents: 1 }), false);
  assert.equal(sharesLook({ documents: 2 }), true);
  assert.equal(sharesLook({ ...state, documents: 1 }), true);
});

test('each scope has its own look, and a window starts where the changes are', () => {
  assert.equal(lookOf(state, 'file'), file);
  assert.equal(lookOf(state, 'document'), state);
  assert.equal(lookOf({ documents: 2 }, 'file').documents, 2);
  assert.deepEqual(ownType(state), ['text size', 'font']);
  assert.deepEqual(ownStyle(state, 'key'), ['italic']);
  assert.deepEqual([ownStyle(state, 'other'), ownType({})], [[], []]);
  assert.equal(firstScope(ownType(state)), 'document');
  assert.equal(firstScope([]), 'file');
});

test('the words say where a change goes', () => {
  assert.equal(scopeName(state, 'file'), 'The whole file (3 documents)');
  assert.equal(scopeName(state, 'document'), 'Only this document: October');
  assert.match(scopeNote('file', ['font']), /keeps its own font/);
  assert.match(scopeNote('document', ['font', 'text size']), /own: font, text size\. The rest follows/);
});

test('only what was changed goes along to the other scope', () => {
  assert.deepEqual(carry({ body: 14, h1: 20, h2: NaN }, { body: 12, h1: 20, h2: 13 }, { body: 10, h1: 17, h2: 15 }), { body: 14, h1: 17, h2: NaN });
});
