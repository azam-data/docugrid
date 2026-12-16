import { test } from 'node:test';
import assert from 'node:assert/strict';
import { numberSample, runningPieces, runningEmpty, sheetGeometry, typeVars, sheetTag } from '../../src/pagelook.js';

const body = {
  label: 'Report Body',
  width_mm: 210,
  height_mm: 297,
  margins: { top: 25, bottom: 22, left: 22, right: 22 },
  header: { start: [{ type: 'document_title' }], center: [], end: [{ type: 'section_title' }] },
  footer: { start: [], center: [{ type: 'page_number' }], end: [] },
  numbering: 'arabic',
  columns: 1,
  watermark: null,
  show_document_title: false,
  generated: [],
};

test('page number samples follow the numbering style', () => {
  assert.equal(numberSample('arabic'), '1');
  assert.equal(numberSample('lower_roman'), 'i');
  assert.equal(numberSample('bangla'), '১');
  assert.equal(numberSample('arabic_indic'), '١');
  // Typst prints "1" when the Master Page has no numbering.
  assert.equal(numberSample('none'), '1');
});

test('header and footer pieces come from the title, section and fields', () => {
  const ctx = { title: 'Liquidity report', sectionTitle: 'Results', numbering: 'lower_roman' };
  assert.deepEqual(runningPieces(body.header.start, ctx), [{ kind: 'text', text: 'Liquidity report' }]);
  assert.deepEqual(runningPieces(body.header.end, ctx), [{ kind: 'text', text: 'Results' }]);
  const [n] = runningPieces(body.footer.center, ctx);
  assert.equal(n.kind, 'field');
  assert.equal(n.text, 'i');
  const mixed = runningPieces([{ type: 'text', text: 'Page' }, { type: 'page_number' }, { type: 'text', text: 'of' }, { type: 'page_count' }], ctx);
  assert.deepEqual(mixed.map((p) => p.text), ['Page', 'i', 'of', 'N']);
  assert.deepEqual(runningPieces([{ type: 'section_title' }], { ...ctx, sectionTitle: null }), [{ kind: 'text', text: '' }]);
  assert.ok(runningEmpty({ start: [], center: [], end: [] }));
  assert.ok(!runningEmpty(body.footer));
});

test('sheet geometry uses the paper size and margins in mm', () => {
  const g = sheetGeometry(body);
  assert.equal(g.width, '210mm');
  assert.equal(g.minHeight, '297mm');
  assert.equal(g.padding, '25mm 22mm 22mm 22mm');
  // Header foot 30% of the top margin above the text area.
  assert.equal(g.header.height, '17.5mm');
  assert.equal(g.footer.height, '15.4mm');
  const wide = sheetGeometry({ ...body, width_mm: 297, height_mm: 210 });
  assert.equal(wide.width, '297mm');
  assert.equal(wide.watermarkTop, '105mm');
});

test('type look becomes CSS variables', () => {
  const v = typeVars({
    body_size_pt: 10.5,
    heading_size_pt: [17, 13.5, 11.5],
    leading_em: 0.65,
    text_color: '#1F2328',
    heading_color: '#0B3D6B',
    link_color: '#0B5CAD',
    callout_fill: '#EEF3F8',
  });
  assert.equal(v['--dg-body-size'], '10.5pt');
  assert.equal(v['--dg-h2-size'], '13.5pt');
  assert.equal(v['--dg-line-height'], '1.364');
  assert.equal(v['--dg-heading-color'], '#0B3D6B');
  assert.deepEqual(typeVars(null), {});
});

test('sheet tag names the Master Page and its columns', () => {
  assert.equal(sheetTag(body, 'x', null), 'Report Body');
  assert.equal(sheetTag(body, 'x', { count: 3, gap_mm: 6 }), 'Report Body · 3 columns');
  assert.equal(sheetTag({ ...body, columns: 2 }, 'x', null), 'Report Body · 2 columns');
  assert.equal(sheetTag(null, 'Old page', null), 'Old page');
});
