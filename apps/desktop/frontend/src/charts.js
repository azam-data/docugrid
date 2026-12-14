// Chart Creator: one slide-over reached three ways (the document's + Chart,
// a Calc selection, or a Data Panel step list sent to Calc). Every chart is
// built from a Calc table so it stays live.
import { call, callInOrder } from './ipc.js';
import { $, h, fill, show, svgUrl, toast } from './dom.js';
import { store, on, emit, absorb } from './store.js';
import { editorCommands, refreshChart } from './editor.js';

const KINDS = [
  ['bar', 'Bar'],
  ['horizontal_bar', 'Horizontal bar'],
  ['stacked_bar', 'Stacked bar'],
  ['line', 'Line'],
  ['dual_axis_combo', 'Bar + line'],
  ['waterfall', 'Waterfall'],
  ['pie', 'Pie'],
  ['donut', 'Donut'],
  ['heatmap', 'Heatmap'],
  ['scatter', 'Scatter'],
];
const POINT_WARNING = 5000;

const cc = {
  editId: null, // chart being edited
  kind: 'bar',
  spec: null,
  binding: null,
  url: null,
  timer: 0,
};

function svgEl(tag, attrs) {
  const el = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
  return el;
}

/** Small glyph for a chart type, drawn with DOM calls. */
function glyph(kind) {
  const s = svgEl('svg', { viewBox: '0 0 40 28', width: 40, height: 28, 'aria-hidden': 'true', class: 'thumb-glyph' });
  const bar = (x, y, w, hgt) => s.appendChild(svgEl('rect', { x, y, width: w, height: hgt, rx: 1 }));
  const line = (pts) => s.appendChild(svgEl('polyline', { points: pts, fill: 'none', 'stroke-width': 2 }));
  switch (kind) {
    case 'horizontal_bar':
      bar(4, 4, 28, 5);
      bar(4, 12, 20, 5);
      bar(4, 20, 12, 5);
      break;
    case 'stacked_bar':
      bar(6, 10, 7, 16);
      bar(17, 4, 7, 22);
      bar(28, 14, 7, 12);
      s.appendChild(svgEl('rect', { x: 6, y: 18, width: 29, height: 1.5, class: 'thumb-accent' }));
      break;
    case 'line':
      line('3,22 13,14 23,17 37,5');
      break;
    case 'dual_axis_combo':
      bar(5, 14, 7, 12);
      bar(16, 10, 7, 16);
      bar(27, 16, 7, 10);
      line('5,8 18,4 33,9');
      break;
    case 'waterfall':
      bar(3, 6, 6, 20);
      bar(12, 6, 6, 6);
      bar(21, 12, 6, 5);
      bar(30, 10, 6, 16);
      break;
    case 'pie':
    case 'donut':
      s.appendChild(svgEl('circle', { cx: 20, cy: 14, r: 11 }));
      s.appendChild(svgEl('path', { d: 'M20 14 L20 3 A11 11 0 0 1 31 14 Z', class: 'thumb-accent' }));
      if (kind === 'donut') s.appendChild(svgEl('circle', { cx: 20, cy: 14, r: 5, class: 'thumb-hole' }));
      break;
    case 'heatmap':
      for (let r = 0; r < 3; r += 1) for (let c = 0; c < 4; c += 1) {
        const el = svgEl('rect', { x: 4 + c * 8, y: 3 + r * 8, width: 7, height: 7, opacity: 0.25 + ((r + c) % 4) * 0.25 });
        s.appendChild(el);
      }
      break;
    case 'scatter':
      for (const [x, y] of [[6, 20], [12, 15], [18, 18], [24, 9], [30, 11], [35, 5]]) s.appendChild(svgEl('circle', { cx: x, cy: y, r: 2 }));
      break;
    default:
      bar(5, 12, 7, 14);
      bar(16, 5, 7, 21);
      bar(27, 16, 7, 10);
  }
  return s;
}

function renderThumbs() {
  fill(
    $('cc-thumb-grid'),
    KINDS.map(([kind, label]) =>
      h(
        'button',
        {
          class: `chart-thumb${kind === cc.kind ? ' active' : ''}`,
          type: 'button',
          dataset: { kind },
          'aria-pressed': String(kind === cc.kind),
          onclick: () => {
            cc.kind = kind;
            renderThumbs();
            schedule();
          },
        },
        glyph(kind),
        h('span', null, label),
      ),
    ),
  );
}

async function loadTables(preferred, columns) {
  const ov = await call('calc_overview');
  if (ov.kind !== 'calc_overview') return;
  store.overview = ov;
  const select = $('cc-source');
  fill(
    select,
    ov.tables.length ? null : h('option', { value: '' }, 'No tables yet'),
    ov.tables.map((t) => h('option', { value: t.name, selected: t.name === preferred }, `${t.name} (${t.rows} rows)`)),
  );
  renderColumns(columns);
}

function currentTable() {
  const name = $('cc-source').value;
  return store.overview && store.overview.tables.find((t) => t.name === name);
}

function renderColumns(preselect) {
  const t = currentTable();
  if (!t) {
    fill($('cc-col-checks'), h('div', { class: 'muted' }, 'Make a table in Tables & Calc, or send data from the Data Panel, then come back.'));
    fill($('cc-category'));
    return;
  }
  const pre = preselect && preselect.length ? preselect : null;
  // First column is the usual category; the rest are values.
  const category = pre && pre.length > 1 ? pre[0] : t.columns[0];
  fill(
    $('cc-category'),
    h('option', { value: '' }, '(row numbers)'),
    t.columns.map((c) => h('option', { value: c, selected: c === category }, c)),
  );
  const values = pre ? pre.filter((c) => c !== category) : t.columns.slice(1, 3);
  fill(
    $('cc-col-checks'),
    t.columns.map((c) =>
      h(
        'div',
        { class: 'layer-check-row' },
        h('label', null, h('input', { type: 'checkbox', class: 'cc-value', value: c, checked: values.includes(c), onchange: schedule }), ` ${c}`),
        h('label', { class: 'muted cc-right-axis' }, h('input', { type: 'checkbox', class: 'cc-right', value: c, onchange: schedule }), ' right axis'),
      ),
    ),
  );
  schedule();
}

function schedule() {
  window.clearTimeout(cc.timer);
  cc.timer = window.setTimeout(buildPreview, 200);
}

async function buildPreview() {
  const t = currentTable();
  const box = $('cc-live-preview');
  $('cc-submit-btn').disabled = true;
  if (!t) {
    fill(box);
    return;
  }
  const right = new Set([...document.querySelectorAll('.cc-right:checked')].map((i) => i.value));
  const series = [...document.querySelectorAll('.cc-value:checked')].map((i) => ({ column: i.value, right_axis: cc.kind === 'dual_axis_combo' && right.has(i.value) }));
  const category = $('cc-category').value || null;
  if (!series.length) {
    fill(box, h('div', { class: 'muted' }, 'Tick at least one value column.'));
    return;
  }
  const skipTotals = $('cc-skip-totals').checked;
  const r = await call('chart_from_table', { table: t.name, kind: cc.kind, category_column: category, series_columns: series, skip_totals: skipTotals });
  if (r.kind !== 'chart_spec') {
    fill(box, h('div', { class: 'preview-warning' }, r.message || 'This chart could not be drawn.'));
    return;
  }
  // Group totals ("Total" rows) would dwarf the bars they sum: left out unless asked for.
  show($('cc-totals-row'), r.total_rows > 0);
  $('cc-totals-label').textContent = `Leave out ${r.total_rows === 1 ? 'the Total row' : `${r.total_rows} Total rows`}`;
  const spec = { ...r.spec, data_labels: $('cc-labels').checked };
  const title = $('cc-title').value.trim();
  if (title) spec.title = title;
  else delete spec.title;
  show($('cc-dos-warning'), r.points > POINT_WARNING);
  $('cc-dos-warning').textContent = `This chart has ${r.points.toLocaleString()} points. Charts over ${POINT_WARNING.toLocaleString()} points are hard to read and slow to print; a Group step in the Data Panel can summarise them.`;
  const drawn = await call('chart_render', { spec });
  if (drawn.kind !== 'chart') {
    fill(box, h('div', { class: 'preview-warning' }, drawn.message || 'This chart could not be drawn.'));
    return;
  }
  if (cc.url) URL.revokeObjectURL(cc.url);
  cc.url = svgUrl(drawn.svg);
  fill(box, h('img', { class: 'chart-img', src: cc.url, alt: 'Chart preview' }));
  cc.spec = spec;
  cc.binding = { table: t.name, category_column: category, series_columns: series.map((s) => s.column) };
  if (skipTotals && r.total_rows > 0) cc.binding.skip_totals = true;
  if (!category) delete cc.binding.category_column;
  $('cc-submit-btn').disabled = false;
}

async function submit() {
  if (!cc.spec) return;
  const btn = $('cc-submit-btn');
  btn.disabled = true;
  const r = await callInOrder('chart_save', { id: cc.editId || undefined, spec: cc.spec, binding: cc.binding });
  btn.disabled = false;
  if (r.kind !== 'chart_saved') {
    toast(r.message || 'The chart was not saved.', 'error');
    return;
  }
  absorb(await call('state'));
  const caption = $('cc-caption').value.trim();
  close();
  if (cc.editId) {
    refreshChart(r.id);
    toast('Chart updated.');
  } else {
    emit('show-workspace', 'document');
    editorCommands.chart(r.id, caption);
  }
}

function open(opts = {}) {
  cc.editId = opts.edit || null;
  cc.spec = null;
  $('cc-heading').textContent = cc.editId ? 'Edit chart' : 'New chart';
  $('cc-submit-btn').textContent = cc.editId ? 'Update chart' : 'Insert chart';
  $('cc-title').value = '';
  $('cc-caption').value = '';
  show($('cc-caption-row'), !cc.editId);
  $('cc-labels').checked = false;
  $('cc-skip-totals').checked = true;
  show($('cc-totals-row'), false);
  show($('cc-dos-warning'), false);
  fill($('cc-live-preview'));
  renderThumbs();
  show($('chart-creator-drawer'), true);
  loadTables(opts.table, opts.columns);
}

function close() {
  show($('chart-creator-drawer'), false);
}

export function initCharts() {
  on('new-chart', (opts) => open(opts || {}));
  on('edit-chart', (id) => open({ edit: id }));
  $('cc-source').addEventListener('change', () => renderColumns(null));
  $('cc-category').addEventListener('change', schedule);
  $('cc-title').addEventListener('input', schedule);
  $('cc-labels').addEventListener('change', schedule);
  $('cc-skip-totals').addEventListener('change', schedule);
  $('cc-submit-btn').addEventListener('click', submit);
  $('cc-cancel').addEventListener('click', close);
  $('cc-close').addEventListener('click', close);
}
