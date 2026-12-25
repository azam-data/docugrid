import { test } from 'node:test';
import assert from 'node:assert/strict';
import { contentsFromForm, crossRefTargets, editedNote, noteText } from '../../src/notesmodel.js';
import { blockToNode, nodeToBlock } from '../../src/ast.js';
import { schema } from '../../src/schema.js';

const T = (text, marks) => ({ type: 'text', text, ...(marks && { marks }) });

test('a note keeps the look and the values of what was not changed', () => {
  const note = [T('See '), T('Basel III', { italic: true }), T(', '), { type: 'data_pill', reference: 'Summary!C2' }, T('.')];
  assert.equal(noteText(note), 'See Basel III, \uFFFC.');
  assert.deepEqual(editedNote(note, noteText(note)), note);
  assert.deepEqual(editedNote(note, 'See Basel III, \uFFFC today.'), [...note.slice(0, 4), T(' today.')]);
  assert.deepEqual(editedNote(note, 'See Basel IIIb, \uFFFC.'), [note[0], T('Basel IIIb', { italic: true }), ...note.slice(2)]);
  assert.deepEqual(editedNote(note, 'In \uFFFC now'), [T('In '), note[3], T(' now')]);
});

test('a new note is plain text with its line ends', () => {
  assert.deepEqual(editedNote([], ' One\r\nTwo \uFFFC'), [T('One'), { type: 'line_break' }, T('Two ')]);
  assert.deepEqual(editedNote([T('Old')], '  '), []);
});

test('what a cross-reference can go to, numbered as the pages number it', () => {
  const b = (type, id, attrs = {}, text = '') => ({ type, id, attrs, text });
  const blocks = [
    b('heading', 'h1', { level: 1 }, 'Capital'),
    b('paragraph', 'p', {}, 'Text'),
    b('heading', 'h2', { level: 2 }, 'Tier 1'),
    b('table_ref', 't1', { table: 'Loans', caption: [] }),
    b('image', 'i1', { alt: 'Head office', caption: [T('The office')] }),
    b('chart_ref', 'c1', { caption: [] }),
    b('equation', 'e1', { latex: 'x^2' }),
    b('heading', 'h3', { level: 1 }, 'Liquidity'),
    b('heading', 'h4', { level: 2 }, ''),
  ];
  assert.deepEqual(crossRefTargets(blocks).map((t) => t.line), ['Capital', '\u2003Tier 1', 'Table 1: Loans', 'Figure 1: The office', 'Figure 2', 'Equation 1: x^2', 'Liquidity']);
  const look = { number_headings: true, number_equations: false, table_supplement: 'Tabelle' };
  assert.deepEqual(crossRefTargets(blocks, look).map((t) => t.name), ['Section 1', 'Section 1.1', 'Tabelle 1', 'Figure 1', 'Figure 2', 'equation', 'Section 2']);
});

test('a contents list follows the theme’s title and all levels unless told', () => {
  const look = { contents_title: 'Contents', tables_title: 'List of tables', figures_title: 'List of figures' };
  assert.deepEqual(contentsFromForm({ list: 'headings', title: 'Contents', levels: '3' }, look).attrs, { list: 'headings', title: null, levels: null });
  assert.deepEqual(contentsFromForm({ list: 'headings', title: '', levels: '2' }, look).attrs, { list: 'headings', title: '', levels: 2 });
  assert.deepEqual(contentsFromForm({ list: 'tables', title: 'Tables', levels: '1' }, look).attrs, { list: 'tables', title: 'Tables', levels: null });
  assert.ok(contentsFromForm({ list: 'tables', title: 'x'.repeat(201), levels: '3' }, look).error);
});

test('endnotes and contents lists go to the editor and back', () => {
  const para = { id: 'p1', content: { type: 'paragraph', style: 'normal', align: 'start', inlines: [T('A'), { type: 'footnote', inlines: [T('F')] }, { type: 'footnote', inlines: [T('E')], endnote: true }] } };
  assert.deepEqual(nodeToBlock(blockToNode(para)).content.inlines, para.content.inlines);
  for (const content of [{ type: 'contents', list: 'headings' }, { type: 'contents', list: 'headings', title: '', levels: 2 }, { type: 'contents', list: 'tables', title: 'Tables' }]) {
    assert.deepEqual(nodeToBlock(blockToNode({ id: 'c', content })).content, content);
  }
});

test('a copied note is read back, and a broken one is not', () => {
  const [{ getAttrs }] = schema.nodes.footnote.spec.parseDOM;
  const dom = (v) => ({ getAttribute: () => v });
  const attrs = { inlines: [T('E')], endnote: true };
  assert.deepEqual(getAttrs(dom(JSON.stringify(attrs))), attrs);
  assert.equal(getAttrs(dom('{"inlines":7}')), false);
  assert.equal(getAttrs(dom('nonsense')), false);
});
