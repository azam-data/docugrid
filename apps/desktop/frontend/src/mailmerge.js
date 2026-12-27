// Mail merge (Phase MD) in the Publish panel: the open document once for each
// row of a Calc table, whose columns fill the document settings of their name.
import { callInOrder } from './ipc.js';
import { $, fill, h, show, toast } from './dom.js';
import { store } from './store.js';
import { saveSettings } from './settings.js';
import { settingReference } from './settingsmodel.js';
import { columnsLines, mergeRequest, withColumns } from './mailmergemodel.js';

/** What the app core says of the chosen table; null when it can't be used. */
let table = null;
let redraw = () => {};

/** Fills a list and keeps the choice made, if it is still there. */
function options(select, choices) {
  const before = select.value;
  fill(
    select,
    choices.map(([value, label]) => h('option', { value }, label)),
  );
  if (choices.some(([value]) => value === before)) select.value = before;
}

/** Whether there is a Calc table to take rows from. */
export async function listMergeTables() {
  const r = await callInOrder('calc_overview');
  const tables = r.tables ?? [];
  options(
    $('select-merge-table'),
    tables.map((t) => [t.name, `${t.name} (${t.rows} ${t.rows === 1 ? 'row' : 'rows'})`]),
  );
  return tables.length > 0;
}

/** Shows what the chosen table gives, then has the pages drawn again. */
export async function showMerge() {
  const name = $('select-merge-table').value;
  const r = await callInOrder('mail_merge_table', { table: name, name_by: $('select-merge-name').value || null });
  if (r.kind === 'error' && $('select-merge-name').value) {
    // The column is one of the table chosen before.
    $('select-merge-name').value = '';
    return showMerge();
  }
  table = r.kind === 'mail_merge_table' ? r : null;
  show($('merge-with-table'), Boolean(table));
  if (table) {
    const { filled, missing } = columnsLines(table.columns);
    const [first] = withColumns([], table.columns);
    fill($('merge-columns'), [
      h('div', null, filled),
      missing && h('div', { class: 'muted' }, missing),
      missing && h('button', { class: 'btn-subtle', type: 'button', id: 'btn-merge-settings', onclick: addColumns }, 'Add them as settings'),
      h('div', { class: 'muted' }, `Then put them in the text as live values, such as ${settingReference(first?.name ?? table.columns.find((c) => c.fills)?.fills ?? 'Name')}.`),
    ]);
    options(
      $('select-merge-name'),
      table.columns.map((c, i) => [i ? c.name : '', c.name]),
    );
    options(
      $('select-merge-row'),
      table.rows.map((row, i) => [String(i), row]),
    );
  } else {
    fill($('merge-columns'), h('div', { class: 'preview-warning' }, r.message || 'The table could not be read.'));
  }
  redraw();
}

async function addColumns() {
  if (await saveSettings(withColumns(store.state.settings, table.columns))) {
    toast('Added to this document’s settings');
    await showMerge();
  }
}

/** The `merge` of a request. */
export const mergeChoice = () =>
  mergeRequest({
    table: $('select-merge-table').value,
    nameBy: $('select-merge-name').value,
    oneFile: $('select-merge-files').value === 'one',
  });

/** The row whose copy the pages show; none when there is none. */
export const mergeRow = () => (table ? { table: $('select-merge-table').value, row: Number($('select-merge-row').value) || 0 } : null);

/** `drawPages` shows the pages of the copy chosen. */
export function initMailMerge(drawPages) {
  redraw = drawPages;
  $('select-merge-table').addEventListener('change', showMerge);
  $('select-merge-name').addEventListener('change', showMerge);
  $('select-merge-row').addEventListener('change', drawPages);
}
