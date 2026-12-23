// Phase 11 part 8: index terms between the form, the editor and the file.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { indexLines, isTerm, termFromForm, termLabel } from '../../src/indexmodel.js';
import { inlinesToNodes, nodesToInlines, blockToNode, nodeToBlock } from '../../src/ast.js';
import { schema } from '../../src/schema.js';

test('a term comes from the form, tidied, or is refused', () => {
  assert.deepEqual(termFromForm({ term: '  Basel  III ', sub: ' ' }).attrs, { term: 'Basel III', sub: null });
  assert.deepEqual(termFromForm({ term: 'Ratios', sub: 'LCR' }).attrs, { term: 'Ratios', sub: 'LCR' });
  assert.ok(termFromForm({ term: ' ', sub: 'LCR' }).error);
  assert.ok(termFromForm({ term: 'x'.repeat(101), sub: '' }).error);
  assert.equal(isTerm('x'.repeat(100)), true);
  assert.equal(isTerm('a\nb'), false);
  assert.equal(termLabel({ term: 'Ratios', sub: 'LCR' }), 'Ratios > LCR');
});

test('marked words and the index keep their form in the file', () => {
  const inlines = [
    { type: 'text', text: 'LCR', marks: { bold: true, index: { term: 'Ratios', sub: 'LCR' } } },
    { type: 'text', text: ' rose', marks: { index: { term: 'Trends' } } },
  ];
  const para = schema.nodes.paragraph.create({ id: 'p1' }, inlinesToNodes(inlines));
  assert.deepEqual(nodesToInlines(para), inlines);
  const block = { id: 'ix', content: { type: 'index' } };
  assert.deepEqual(nodeToBlock(blockToNode(block)).content, block.content);
});

test('the classic editor lists the terms with how many places', () => {
  const terms = [
    { term: 'Capital', places: 1, subs: [] },
    { term: 'Ratios', places: 0, subs: [{ term: 'LCR', places: 3 }] },
  ];
  assert.deepEqual(
    indexLines(terms).map((l) => [l.text, l.sub]),
    [['Capital (1 place)', false], ['Ratios', false], ['LCR (3 places)', true]],
  );
});
