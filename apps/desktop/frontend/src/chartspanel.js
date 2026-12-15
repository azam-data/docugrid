// Charts panel: every chart in the file, grouped by whether the document
// shows it, with a large preview and the chart's details. New, Edit,
// Rename, Duplicate, Delete, Insert into document and Go to in document.
// Rename, Duplicate and Delete are undone with the Undo button here (they
// share Calc's undo steps, as charts follow Calc tables).
import { call, callInOrder } from './ipc.js';
import { $, h, fill, show, svgUrl, toast } from './dom.js';
import { store, on, emit, absorb } from './store.js';
import { editorCommands, promptText, setDocument } from './editor.js';
import { dialog } from './calc.js';
import { KINDS } from './charts.js';

const KIND_LABEL = new Map(KINDS);

const cp = {
  charts: [],
  selected: null,
  urls: new Map(), // chart id → object URL (thumbnail and preview)
  gotoIndex: 0, // which placement Go to shows next
  loading: 0,
};

const label = (c) => c.name || c.title || c.id;

function current() {
  return cp.charts.find((c) => c.id === cp.selected) || null;
}

async function svgFor(id) {
  const r = await call('chart_svg', { id });
  if (r.kind !== 'chart') return null;
  return svgUrl(r.svg);
}

/** Reloads the list (and keeps or moves the selection). */
export async function loadCharts(select) {
  const ticket = ++cp.loading;
  const r = await call('chart_list');
  if (ticket !== cp.loading) return;
  if (r.kind !== 'chart_list') {
    toast(r.message || 'The charts could not be listed.', 'error');
    return;
  }
  cp.charts = r.charts;
  for (const url of cp.urls.values()) URL.revokeObjectURL(url);
  cp.urls.clear();
  await Promise.all(
    cp.charts.map(async (c) => {
      const url = await svgFor(c.id);
      if (url) cp.urls.set(c.id, url);
    }),
  );
  if (ticket !== cp.loading) return;
  if (select) cp.selected = select;
  if (!current()) cp.selected = cp.charts.length ? cp.charts[0].id : null;
  render();
}

function item(c) {
  const url = cp.urls.get(c.id);
  return h(
    'button',
    {
      class: `chart-item${c.id === cp.selected ? ' active' : ''}`,
      type: 'button',
      dataset: { chart: c.id },
      'aria-pressed': String(c.id === cp.selected),
      onclick: () => {
        cp.selected = c.id;
        cp.gotoIndex = 0;
        render();
      },
      ondblclick: () => emit('edit-chart', c.id),
    },
    url ? h('img', { class: 'chart-item-thumb', src: url, alt: '' }) : h('span', { class: 'chart-item-thumb' }),
    h('span', { class: 'chart-item-text' }, h('span', null, label(c)), h('span', { class: 'muted' }, KIND_LABEL.get(c.kind) || c.kind)),
  );
}

function render() {
  const placed = cp.charts.filter((c) => c.blocks.length);
  const loose = cp.charts.filter((c) => !c.blocks.length);
  $('charts-count').textContent = String(cp.charts.length);
  fill(
    $('charts-list'),
    cp.charts.length ? null : h('div', { class: 'panel-section muted' }, 'No charts yet. Make one with + New chart, or from a table in Tables & Calc or a view in the Data Panel.'),
    placed.length ? [h('div', { class: 'charts-group-label' }, 'In the document'), placed.map(item)] : null,
    loose.length ? [h('div', { class: 'charts-group-label' }, 'Not placed yet'), loose.map(item)] : null,
  );
  const c = current();
  for (const id of ['btn-chart-edit', 'btn-chart-rename', 'btn-chart-duplicate', 'btn-chart-insert', 'btn-chart-delete']) $(id).disabled = !c;
  $('btn-chart-goto').disabled = !c || !c.blocks.length;
  $('charts-heading').textContent = c ? label(c) : 'No chart selected';
  const url = c && cp.urls.get(c.id);
  fill(
    $('charts-preview'),
    c ? (url ? h('img', { src: url, alt: `Chart ${label(c)}` }) : h('div', { class: 'preview-warning' }, 'This chart could not be drawn.')) : null,
  );
  if (!c) {
    fill($('charts-details'), h('div', { class: 'muted' }, 'Pick a chart on the left.'));
    return;
  }
  const row = (k, v) => [h('dt', null, k), h('dd', null, v)];
  const used = c.blocks.length ? `${c.blocks.length} place${c.blocks.length === 1 ? '' : 's'} in the document` : 'Not in the document yet';
  fill(
    $('charts-details'),
    h(
      'dl',
      null,
      row('Name', c.name || '(none)'),
      row('Title', c.title || '(none)'),
      row('Type', KIND_LABEL.get(c.kind) || c.kind),
      row('Data', c.source),
      row('Updates', c.live ? 'Follows its data' : 'Fixed values'),
      row('Used', used),
    ),
  );
}

async function afterChange(r, select) {
  if (r.kind === 'error') {
    toast(r.message, 'error');
    return false;
  }
  absorb(r);
  if (r.document) setDocument(r.document, true);
  emit('charts-changed');
  emit('calc-changed', 'charts');
  await loadCharts(select);
  return true;
}

function rename() {
  const c = current();
  if (!c) return;
  promptText('Chart name', c.name || '', async (value) => {
    await afterChange(await callInOrder('chart_rename', { id: c.id, name: value }), c.id);
  });
}

async function duplicate() {
  const c = current();
  if (!c) return;
  const r = await callInOrder('chart_duplicate', { id: c.id });
  if (r.kind !== 'chart_saved') {
    toast(r.message || 'The chart was not copied.', 'error');
    return;
  }
  absorb(await call('state'));
  emit('calc-changed', 'charts');
  await loadCharts(r.id);
  toast('Copied. The copy is not in the document yet.');
}

function remove() {
  const c = current();
  if (!c) return;
  const n = c.blocks.length;
  const intro = n
    ? `"${label(c)}" is shown in the document ${n === 1 ? 'once' : `${n} times`}. Deleting it also removes it from the document. Undo brings both back.`
    : `Delete "${label(c)}"? Undo brings it back.`;
  dialog(
    'Delete chart',
    intro,
    [],
    n ? 'Delete chart and remove from document' : 'Delete chart',
    async () => afterChange(await callInOrder('chart_delete', { id: c.id, remove_from_document: n > 0 })),
    true,
  );
}

function insert() {
  const c = current();
  if (!c) return;
  emit('show-workspace', 'document');
  editorCommands.chart(c.id, '');
  toast(`Inserted "${label(c)}" where the cursor was.`);
}

function goTo() {
  const c = current();
  if (!c || !c.blocks.length) return;
  const block = c.blocks[cp.gotoIndex % c.blocks.length];
  cp.gotoIndex += 1;
  emit('show-workspace', 'document');
  emit('go-to-block', block);
}

export function initChartsPanel() {
  on('workspace', (name) => {
    if (name === 'charts') loadCharts();
  });
  // A chart made or changed elsewhere (creator, Calc, Data Panel, undo).
  on('charts-changed', (id) => {
    if (store.workspace === 'charts') loadCharts(typeof id === 'string' ? id : undefined);
  });
  on('calc-changed', (from) => {
    if (from !== 'charts' && store.workspace === 'charts') loadCharts();
  });
  on('document-loaded', () => {
    cp.selected = null;
    if (store.workspace === 'charts') loadCharts();
  });
  $('btn-charts-new').addEventListener('click', () => emit('new-chart', { keep: true }));
  $('btn-charts-new-pivot').addEventListener('click', () => {
    emit('show-workspace', 'data');
    $('btn-pivot-builder').click();
  });
  $('btn-chart-edit').addEventListener('click', () => current() && emit('edit-chart', current().id));
  $('btn-chart-rename').addEventListener('click', rename);
  $('btn-chart-duplicate').addEventListener('click', duplicate);
  $('btn-chart-delete').addEventListener('click', remove);
  $('btn-chart-insert').addEventListener('click', insert);
  $('btn-chart-goto').addEventListener('click', goTo);
}
