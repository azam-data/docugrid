// Phase 11 part 8: citations between the form, the editor and the file.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { citeLabel, sourceFromForm, suggestId } from '../../src/citemodel.js';
import { inlinesToNodes, nodesToInlines, blockToNode, nodeToBlock } from '../../src/ast.js';
import { schema } from '../../src/schema.js';

test('a citation is written as the app core writes it', () => {
  assert.equal(citeLabel('author_date', 'Bangladesh Bank, 2023a', '4'), '(Bangladesh Bank, 2023a, p. 4)');
  assert.equal(citeLabel('author_date', 'Rahman and Akter, 2021', '10-12'), '(Rahman and Akter, 2021, pp. 10-12)');
  assert.equal(citeLabel('numbered', '3', ''), '[3]');
  assert.equal(citeLabel('numbered', '3', ' 7 '), '[3, p. 7]');
});

test('a new source gets a key from its author and year', () => {
  assert.equal(suggestId(['Rahman, Azam'], 'T', 2021, []), 'rahman2021');
  assert.equal(suggestId(['Bangladesh Bank'], 'T', 2023, ['bangladeshbank2023']), 'bangladeshbank2023-2');
  assert.equal(suggestId([], 'Basel III', null, []), 'baseliii');
  const made = sourceFromForm({ kind: 'book', authors: ' Rahman, Azam \n\n Akter, Nila', title: ' Liquidity ', year: '2021', container: '', publisher: 'UPL', url: '' }, []);
  assert.deepEqual(made.source, { id: 'rahman2021', kind: 'book', title: 'Liquidity', authors: ['Rahman, Azam', 'Akter, Nila'], year: 2021, publisher: 'UPL' });
});

test('a form that the file would refuse is refused here', () => {
  assert.ok(sourceFromForm({ title: '' }, []).error);
  assert.ok(sourceFromForm({ title: 'T', year: '20x3' }, []).error);
  assert.ok(sourceFromForm({ title: 'T', url: 'http://bb.org.bd' }, []).error);
  assert.ok(sourceFromForm({ title: 'T', id: 'a b' }, []).error);
  assert.ok(sourceFromForm({ title: 'T', id: 'x' }, ['x']).error);
  // Changing a source keeps its key.
  assert.equal(sourceFromForm({ title: 'T', id: 'ignored' }, ['x'], 'x').source.id, 'x');
});

test('citations and the reference list go to the file and back', () => {
  const inlines = [{ type: 'text', text: 'As shown ' }, { type: 'citation', source: 'bb2023', pages: '4' }, { type: 'citation', source: 'ra' }];
  const para = schema.nodes.paragraph.create({ id: 'b1' }, inlinesToNodes(inlines));
  assert.deepEqual(nodesToInlines(para), inlines);
  for (const content of [{ type: 'bibliography' }, { type: 'bibliography', all: true }]) {
    const block = { id: 'b2', content };
    assert.deepEqual(nodeToBlock(blockToNode(block)).content, content);
  }
});
