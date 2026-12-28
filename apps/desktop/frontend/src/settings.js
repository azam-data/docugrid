// Document settings (Phase MD): named values, such as the period, that give
// each document of the file its own numbers from the shared data.
import { $, fill, h, show, toast } from './dom.js';
import { absorb, emit, on, store } from './store.js';
import { callInOrder } from './ipc.js';
import { dialog } from './calc.js';
import { insertLiveValue, reloadDocument } from './editor.js';
import { SETTING_TYPES, sameSettings, settingReference, settingRows, settingsFrom } from './settingsmodel.js';

const INTRO = [
  'Each document in the file has settings of its own, such as its period. Views, formulas and live values that read a setting then show this document’s numbers.',
  'In the text and in Calc, write Settings[Period]. In a Filter rows step or a pivot table’s filter, pick the setting in place of a value.',
];

/** Gives the document these settings, as one step of its undo; false when it
 * can't have them. */
export async function saveSettings(settings) {
  const r = await callInOrder('edit', { label: 'Document settings', commands: [{ op: 'set_settings', settings }] });
  if (r.kind === 'error') {
    toast(r.message, 'error');
    return false;
  }
  absorb(r);
  await reloadDocument();
  emit('document-changed');
  return true;
}

export function openSettings() {
  if (!store.state) return;
  const before = store.state.settings;
  const rows = settingRows(before, store.state.missing_settings);
  if (!rows.length) rows.push({ name: 'Period', type: 'text', text: '', missing: true });
  const list = h('div', { class: 'settings-list' });

  const line = (row) => {
    const value = h('input', {
      type: row.type === 'date' ? 'date' : 'text',
      'aria-label': `Value of ${row.name || 'the new setting'}`,
      placeholder: row.missing ? 'Not set in this document' : 'Value',
      oninput: (e) => (row.text = e.target.value),
    });
    value.value = row.text;
    const name = h('input', { 'aria-label': 'Name', placeholder: 'Name', maxlength: 60, oninput: (e) => (row.name = e.target.value) });
    name.value = row.name;
    const type = h(
      'select',
      {
        'aria-label': `Kind of ${row.name || 'the new setting'}`,
        onchange: (e) => {
          row.type = e.target.value;
          draw();
        },
      },
      Object.entries(SETTING_TYPES).map(([id, label]) => h('option', { value: id, selected: id === row.type }, label)),
    );
    const known = before.some((s) => s.name === row.name);
    const insert = h('button', { class: 'btn-subtle', type: 'button', disabled: !known, title: known ? `Put ${row.name} in the text, at the cursor` : 'Save the setting first' }, 'Insert');
    insert.onclick = () => {
      show($('modal-calc'), false);
      insertLiveValue(settingReference(row.name));
    };
    const remove = h('button', { class: 'icon-btn', type: 'button', title: 'Remove', 'aria-label': `Remove ${row.name}` }, '✕');
    remove.onclick = () => {
      rows.splice(rows.indexOf(row), 1);
      draw();
    };
    return [name, type, value, insert, remove];
  };
  const draw = () => fill(list, rows.flatMap(line));
  draw();

  const add = h('button', { class: 'btn-subtle', type: 'button' }, '+ Add a setting');
  add.onclick = () => {
    rows.push({ name: '', type: 'text', text: '', missing: false });
    draw();
    list.children[list.children.length - 5].focus();
  };
  const body = h('div', null, INTRO.map((text) => h('p', { class: 'muted' }, text)), list, add);
  dialog('Document settings', body, [], 'Save settings', async () => {
    const { settings, problem } = settingsFrom(rows);
    if (problem) {
      toast(problem, 'error');
      return false;
    }
    if (sameSettings(settings, before)) return true;
    return saveSettings(settings);
  });
}

// The shared tables and charts show the open document's numbers: they are
// others after a change of its settings, its undo, or another document.
let shown = null;
on('state', (state) => {
  const now = JSON.stringify([state.document, state.settings]);
  const changed = shown !== null && shown !== now;
  shown = now;
  if (changed) emit('calc-changed', 'settings');
});
