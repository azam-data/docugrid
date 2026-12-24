// Phase WP: spacing and indents between the window's form, the editor and
// the app core.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { blockToNode, nodeToBlock } from '../../src/ast.js';
import { cleanFormat, formatChange, formatCss, formatFromForm, formFromFormat, indentBy, listPart, readFormat, spaceToggle, withFormat } from '../../src/paragraphmodel.js';

const full = {
  space_before_pt: 0,
  space_after_pt: 18,
  line_percent: 150,
  indent_start_tenths_mm: 127,
  indent_end_tenths_mm: 50,
  first_line_tenths_mm: -80,
};

/** The form's values as the window reads them. */
const typed = (form) =>
  Object.fromEntries(Object.entries(form).map(([k, v]) => [k, k === 'special' ? v : v === '' ? NaN : Number(v)]));

test('a format goes to the form and back unchanged', () => {
  for (const f of [null, full, { first_line_tenths_mm: 100 }, { space_after_pt: 0 }, { line_percent: 115 }]) {
    assert.deepEqual(formatFromForm(typed(formFromFormat(f))).format, f);
  }
});

test('values the file would refuse are refused here', () => {
  const refused = (change) => formatFromForm({ ...typed(formFromFormat(null)), ...change }).error;
  assert.match(refused({ before: 201 }), /0 to 200/);
  assert.match(refused({ after: 1.5 }), /whole points/);
  assert.match(refused({ line: 0.5 }), /0.7 to 4/);
  assert.match(refused({ line: NaN }), /0.7 to 4/);
  assert.match(refused({ start: -1 }), /0 to 100/);
  assert.match(refused({ end: NaN }), /0 to 100/);
  assert.match(refused({ special: 'hanging', by: 0 }), /up to 50/);
  // Not looked at while the first line is as the rest.
  assert.equal(refused({ by: NaN }), undefined);
});

test('what the file would not keep is left out', () => {
  assert.equal(cleanFormat({ indent_start_tenths_mm: 0, first_line_tenths_mm: 0 }), null);
  assert.deepEqual(cleanFormat({ space_before_pt: 500, line_percent: 120, other: 1 }), { line_percent: 120 });
  assert.equal(readFormat('{"line_percent":'), null);
  assert.equal(readFormat(null), null);
});

test('the buttons change one thing and leave the rest', () => {
  assert.deepEqual(indentBy(full, 1), { ...full, indent_start_tenths_mm: 227 });
  assert.deepEqual(indentBy({ indent_start_tenths_mm: 50 }, -1), null);
  assert.equal(indentBy({ indent_start_tenths_mm: 950 }, 1).indent_start_tenths_mm, 1000);
  assert.deepEqual(withFormat(full, spaceToggle(full, 'space_after_pt').change), { ...full, space_after_pt: 0 });
  // Automatic: there is space below to take away, none above.
  assert.equal(spaceToggle(null, 'space_after_pt').set, true);
  assert.equal(spaceToggle(null, 'space_before_pt').set, false);
  const change = formatChange(full, { ...full, line_percent: undefined, space_before_pt: 6 });
  assert.deepEqual(withFormat({ space_after_pt: 3, line_percent: 200 }, change), { space_before_pt: 6, space_after_pt: 3 });
});

test('a list turned into paragraphs keeps the space around it at its ends', () => {
  const f = { space_before_pt: 24, space_after_pt: 12, line_percent: 150 };
  assert.deepEqual(listPart(f, 0, 3), { space_before_pt: 24, line_percent: 150 });
  assert.deepEqual(listPart(f, 1, 3), { line_percent: 150 });
  assert.deepEqual(listPart(f, 2, 3), { space_after_pt: 12, line_percent: 150 });
});

test('a block keeps its format through the editor; others have none', () => {
  const inlines = [{ type: 'text', text: 'Hi' }];
  for (const content of [{ type: 'paragraph', style: 'normal', align: 'start', inlines }, { type: 'heading', level: 2, inlines }, { type: 'list', ordered: false, items: [{ inlines }] }]) {
    const block = { id: 'b1', format: full, content };
    assert.deepEqual(nodeToBlock(blockToNode(block)), block);
    assert.equal('format' in nodeToBlock(blockToNode({ id: 'b1', content })), false);
  }
  assert.equal(blockToNode({ id: 'b1', content: { type: 'page_break' } }).attrs.format, undefined);
});

test('the classic editor shows it', () => {
  assert.equal(formatCss(null), '');
  assert.equal(
    formatCss(full, 12),
    'margin-top: 0pt; margin-bottom: 18pt; line-height: calc(var(--dg-line-height, 1.364) * 1.5); margin-inline-start: 12.7mm; margin-inline-end: 5mm; text-indent: -8mm; padding-inline-start: calc(12px + 8mm)',
  );
});
