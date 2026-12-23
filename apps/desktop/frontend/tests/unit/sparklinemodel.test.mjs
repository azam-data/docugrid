// Phase 11 part 7: a sparkline between the file and the editor.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { toAst, toAttrs, DEFAULT_COLOR } from '../../src/sparklinemodel.js';
import { inlinesToNodes, nodesToInlines } from '../../src/ast.js';
import { schema } from '../../src/schema.js';

test('defaults are left out of the file', () => {
  const plain = toAttrs({ reference: ' Loans[Balance] ', style: 'line', color: DEFAULT_COLOR.toLowerCase() });
  assert.deepEqual(plain, { reference: 'Loans[Balance]', style: 'line', color: null });
  assert.deepEqual(toAst(plain), { reference: 'Loans[Balance]' });
  const own = toAttrs({ reference: 'A!B2:B9', style: 'bars', color: '#b91c1c' });
  assert.deepEqual(toAst(own), { reference: 'A!B2:B9', style: 'bars', color: '#b91c1c' });
});

test('sparklines go to the editor and back unchanged', () => {
  const inlines = [
    { type: 'text', text: 'Up ' },
    { type: 'sparkline', reference: 'Loans[Balance]' },
    { type: 'sparkline', reference: 'A!B2:B9', style: 'bars', color: '#B91C1C' },
  ];
  const paragraph = schema.nodes.paragraph.create({ id: 'b1' }, inlinesToNodes(inlines));
  assert.deepEqual(nodesToInlines(paragraph), inlines);
});
