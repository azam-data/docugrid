// The Insert tab (gap 6): the window sends the app core's `insert` command
// for what it shows; docs/samples/insert-cases.json holds both sides to the
// same blocks.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { blockToNode, nodeToBlock } from '../../src/ast.js';
import { boxKind, insertAsk } from '../../src/insertmodel.js';
import { cleanSidebar, newSidebar } from '../../src/sidebarmodel.js';

const { cases } = JSON.parse(readFileSync(new URL('../../../../../docs/samples/insert-cases.json', import.meta.url)));
const ASSET = `${'ab'.repeat(32)}.png`;
const filled = (v) => JSON.parse(JSON.stringify(v).replaceAll('$picture', ASSET).replaceAll('$chart', 'chart-1'));

for (const c of cases) {
  test(`insert: ${c.name}`, () => {
    const { ask, block } = filled(c);
    if (c.box) {
      assert.equal(boxKind(c.box), ask.kind);
      assert.deepEqual(cleanSidebar(newSidebar(c.box, ask.color)), block.sidebar);
      return;
    }
    assert.deepEqual(insertAsk(block), ask);
    // As the editor has it: through its own node and back.
    assert.deepEqual(insertAsk(nodeToBlock(blockToNode({ id: 'b-new', ...block }))), ask);
  });
}

test('a column break is asked for too', () => {
  assert.deepEqual(insertAsk({ content: { type: 'column_break' } }), { kind: 'column_break' });
});

test('more than insert makes goes as an edit', () => {
  const image = { type: 'image', asset: ASSET, alt: '' };
  assert.equal(insertAsk({ content: { ...image, width: 50 } }), null);
  assert.equal(insertAsk({ content: { ...image, caption: [{ type: 'text', text: 'Bold', marks: { bold: true } }] } }), null);
  assert.equal(insertAsk({ content: { type: 'paragraph', inlines: [{ type: 'text', text: 'x' }] }, format: { border: { bottom: true, width_tenths_pt: 10 } } }), null);
  assert.equal(insertAsk({ content: { type: 'paragraph', inlines: [] } }), null);
  assert.equal(insertAsk({ content: { type: 'bibliography', all: true } }), null);
  assert.equal(insertAsk({ content: { type: 'page_break' }, span: true }), null);
  assert.equal(boxKind('other'), null);
});
