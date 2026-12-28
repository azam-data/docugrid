import test from 'node:test';
import assert from 'node:assert/strict';
import { findCommands, shortcutIn } from '../../src/commandmodel.js';

const all = [
  { label: 'Undo', where: 'Home › Edit', tip: 'Undo (Ctrl+Z)', panel: 'document' },
  { label: 'Page break', where: 'Insert › Pages', tip: 'Page break (Ctrl+Enter)', also: 'new page', panel: 'document' },
  { label: 'Page setup', where: 'Layout › Pages', tip: 'Paper, margins, binding and page numbers', also: 'orientation landscape', panel: 'document' },
  { label: 'Page break', where: 'Layout › Pages', tip: 'Page break (Ctrl+Enter)', panel: 'document' },
  { label: 'Row above', where: 'Table › Rows and columns', tip: 'Insert a row above this one', panel: 'document' },
  { label: 'Text colour', where: 'Home › Font', tip: 'Text colour (theme palette)', panel: 'document' },
  { label: 'Undo', where: 'Home › Edit', tip: 'Undo the last Calc change (Ctrl+Z)', panel: 'calc' },
  { label: 'Rows', where: 'Insert › Cells', tip: 'Insert rows above the selection', panel: 'calc' },
  { label: 'Save', where: 'Top bar', tip: 'Save (Ctrl+S)' },
];
const found = (typed, panel = 'document') => findCommands(all, typed, panel).map((c) => `${c.label} ${c.panel || ''}`.trim());

test('commands are found by name, best first', () => {
  assert.deepEqual(found('page br'), ['Page break document']);
  assert.equal(found('page')[0], 'Page break document');
  assert.equal(found('save')[0], 'Save');
  assert.deepEqual(found(''), []);
  assert.deepEqual(found('zebra'), []);
  // A name before a word of a tip.
  assert.deepEqual(found('row'), ['Row above document', 'Rows calc']);
});

test('other words, American spelling and capitals find a command too', () => {
  assert.deepEqual(found('landscape'), ['Page setup document']);
  assert.deepEqual(found('margins'), ['Page setup document']);
  assert.deepEqual(found('text COLOR'), ['Text colour document']);
  assert.deepEqual(found('table row'), ['Row above document']);
});

test('the panel on show comes first, and a command on two tabs is listed once', () => {
  assert.deepEqual(found('undo'), ['Undo document', 'Undo calc']);
  assert.deepEqual(found('undo', 'calc'), ['Undo calc', 'Undo document']);
  assert.equal(found('page break').length, 1);
});

test('a command that can’t be used now gives way, but its own name still finds it first', () => {
  const some = [
    { label: 'Landscape', where: 'Table › Fit on the page', tip: 'On a page of its own', why: 'Click in a table first' },
    { label: 'Page setup', where: 'Layout › Pages', tip: 'Paper and margins', also: 'landscape' },
    { label: 'Rows', where: 'Insert › Cells', tip: 'Insert rows on a page' },
  ];
  assert.deepEqual(findCommands(some, 'landscape').map((c) => c.label), ['Page setup', 'Landscape']);
  assert.equal(findCommands([...some, { label: 'Page', tip: 'landscape' }], 'landscape')[1].label, 'Landscape');
});

test('the shortcut is read from the tip', () => {
  assert.equal(shortcutIn('Find and replace in the whole report (Ctrl+F; Ctrl+H to replace)'), 'Ctrl+F');
  assert.equal(shortcutIn('Move this block up (Alt+Shift+Up)'), 'Alt+Shift+Up');
  assert.equal(shortcutIn('Superscript, as in 10² (Ctrl+Shift+=)'), 'Ctrl+Shift+=');
  assert.equal(shortcutIn('Change case (Shift+F3 goes round small letters)'), 'Shift+F3');
  assert.equal(shortcutIn('Remove duplicate rows (all columns)'), '');
  assert.equal(shortcutIn(undefined), '');
});
