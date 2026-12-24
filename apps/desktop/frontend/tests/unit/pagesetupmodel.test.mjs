// Phase WP: Page setup between the window's form and the app core.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { copyName, formFromSetup, setupFromForm, textArea } from '../../src/pagesetupmodel.js';

const body = {
  label: 'Report Body',
  paper: 'a4',
  orientation: 'portrait',
  margins: { top: 25, bottom: 22, left: 22, right: 22 },
  binding: { width_mm: 0, side: 'left' },
  numbering: 'arabic',
  restart_numbering: false,
  mirror_margins: false,
  different_first: false,
  different_even: false,
  show_document_title: false,
  generated: [],
  line_numbers: { every: 0 },
};

test('a page goes to the form and back unchanged', () => {
  assert.deepEqual(setupFromForm(formFromSetup(body)).setup, body);
  const own = {
    ...body,
    paper: { custom: { width_mm: 176, height_mm: 250 } },
    orientation: 'landscape',
    binding: { width_mm: 10, side: 'top' },
    mirror_margins: true,
    different_first: true,
    different_even: true,
    generated: ['table_of_contents', 'list_of_figures'],
  };
  assert.deepEqual(setupFromForm(formFromSetup(own)).setup, own);
});

test('a custom size wider than high is a landscape page', () => {
  const { setup } = setupFromForm({ ...formFromSetup(body), paper: 'custom', width: 300, height: 200 });
  assert.deepEqual(setup.paper, { custom: { width_mm: 200, height_mm: 300 } });
  assert.equal(setup.orientation, 'landscape');
  assert.equal(textArea(setup).width, 300 - 44);
});

test('values the file would refuse are refused here', () => {
  const form = formFromSetup(body);
  const refused = (change) => setupFromForm({ ...form, ...change }).error;
  assert.match(refused({ name: '  ' }), /name/);
  assert.match(refused({ top: 4 }), /5 to 80/);
  assert.match(refused({ left: NaN }), /5 to 80/);
  assert.match(refused({ binding: 51 }), /0 to 50/);
  assert.match(refused({ paper: 'custom', width: 40, height: 200 }), /50 to 558/);
  assert.match(refused({ paper: 'custom', width: 70, height: 200 }), /30 mm for text/);
  assert.equal(refused({}), undefined);
});

test('the room for text has the binding margin taken off its side', () => {
  assert.deepEqual(textArea(body), { width: 166, height: 250 });
  assert.deepEqual(textArea({ ...body, binding: { width_mm: 10, side: 'right' } }), { width: 156, height: 250 });
  assert.deepEqual(textArea({ ...body, binding: { width_mm: 10, side: 'top' } }), { width: 166, height: 240 });
});

test('a copy gets a free name', () => {
  assert.equal(copyName('Report Body', ['Report Body', 'Cover']), 'Report Body 2');
  assert.equal(copyName('Report Body 2', ['Report Body', 'report body 2']), 'Report Body 3');
});

test('line numbers go to the form and back, and every 0 takes them away', () => {
  const lined = { ...body, line_numbers: { restart: 'section', every: 5 } };
  const form = formFromSetup(lined);
  assert.equal(form.lines, 'section');
  assert.equal(form.every, 5);
  assert.deepEqual(setupFromForm(form).setup, lined);
  assert.deepEqual(setupFromForm({ ...form, lines: 'none' }).setup.line_numbers, { every: 0 });
  assert.match(setupFromForm({ ...form, every: 0 }).error, /1 to 100/);
});
