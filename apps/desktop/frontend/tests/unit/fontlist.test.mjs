import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fontGroups, cssFontList } from '../../src/fontlist.js';
import { typeVars } from '../../src/pagelook.js';

const answer = {
  kind: 'fonts',
  families: ['Noto Sans', 'Noto Sans Bengali', 'Noto Naskh Arabic'],
  installed: [
    { family: 'Calibri', embedding: 'free', bangla: false },
    { family: 'Nikosh', embedding: 'pdf_only', bangla: true },
    { family: 'Locked Sans', embedding: 'never', bangla: false },
  ],
};

test('bundled fonts come first, then the PC fonts with their licence', () => {
  const groups = fontGroups(answer, '');
  assert.deepEqual(groups.map((g) => g.label), ['Bundled with DocuGrid', 'On this PC']);
  assert.deepEqual(groups[0].options.map((o) => o.value), answer.families);
  const [calibri, nikosh, locked] = groups[1].options;
  assert.equal(calibri.disabled, false);
  assert.match(calibri.title, /Noto Sans Bengali/);
  assert.equal(nikosh.disabled, false);
  assert.equal(nikosh.title, 'kept out of the .dgd file by its licence');
  assert.equal(locked.disabled, true);
  assert.equal(locked.label, 'Locked Sans (not allowed in PDF)');
});

test("a document font this PC lacks stays in the list", () => {
  const groups = fontGroups(answer, 'Garamond');
  const last = groups[groups.length - 1];
  assert.equal(last.label, 'In this document');
  assert.equal(last.options[0].value, 'Garamond');
  assert.equal(last.options[0].label, 'Garamond (not on this PC)');
  assert.equal(fontGroups(answer, 'Calibri').length, 2);
  assert.equal(fontGroups({ families: ['Noto Sans'], installed: [] }, '').length, 1);
});

test('the editor uses the document font, then Noto', () => {
  assert.equal(cssFontList(null), '"Noto Sans", "Noto Sans Bengali", "Noto Naskh Arabic", sans-serif');
  assert.equal(cssFontList('Calibri'), '"Calibri", "Noto Sans", "Noto Sans Bengali", "Noto Naskh Arabic", sans-serif');
  const vars = typeVars({ body_size_pt: 10.5, heading_size_pt: [17, 13.5, 11.5], leading_em: 0.65, font: 'Calibri' });
  assert.equal(vars['--dg-font'], cssFontList('Calibri'));
});
