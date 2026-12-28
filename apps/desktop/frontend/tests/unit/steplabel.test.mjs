import assert from 'node:assert/strict';
import { test } from 'node:test';
import { EditorState } from 'prosemirror-state';
import { docToNode } from '../../src/ast.js';
import { schema } from '../../src/schema.js';
import { markLabel } from '../../src/steplabel.js';

const text = (t, marks) => ({ type: 'text', text: t, ...(marks && { marks }) });
const doc = docToNode({
  sections: [{ id: 's', master_page: 'Report Body', blocks: [{ id: 'p', content: { type: 'paragraph', inlines: [text('Deposits '), text('grew', { bold: true, size: 14 })] } }] }],
});
const { marks } = schema;

test('a change to the look of words is a step with a name of its own', () => {
  const tr = () => EditorState.create({ doc }).tr;
  const font = marks.font.create({ value: 'Lora' });
  assert.equal(markLabel(tr().removeMark(2, 15, marks.font).addMark(2, 15, font)), 'Font');
  assert.equal(markLabel(tr().addMark(2, 6, marks.size.create({ value: 9 }))), 'Font size');
  assert.equal(markLabel(tr().removeMark(2, 15, marks.bold)), 'Bold');
  assert.equal(markLabel(tr().addMark(2, 6, font).addMark(2, 6, marks.bold.create())), 'Formatting');
});

test('typing, and nothing at all, have none', () => {
  const tr = () => EditorState.create({ doc }).tr;
  assert.equal(markLabel(tr()), null);
  assert.equal(markLabel(tr().insertText('x', 2)), null);
  assert.equal(markLabel(tr().insertText('x', 2).addMark(2, 3, marks.bold.create())), null);
});
