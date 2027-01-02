// Chart Creator: one slide-over reached from the document's + Chart, a Calc
// selection, the Data Panel or the pivot table builder. Every chart reads a
// Calc table or a Data view, so it stays live.
import { call, callInOrder } from './ipc.js';
import { $, h, fill, show, svgUrl, toast } from './dom.js';
import { store, on, emit, absorb } from './store.js';
import { linkedHeading } from './relations.js';
import { editorCommands, refreshChart } from './editor.js';

export const KINDS = [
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
  keep: false, // made from the Charts panel: saved, not placed in the document
  kind: 'bar',
  views: [], // Data views: { id, label, pivot }
  columns: new Map(), // Data view id → column names
  linked: new Map(), // Data view id → columns of linked tables, as pivot_fields gives them
  links: false, // whether the report links any tables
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

const viewLabel = (p, all) => {
  if (p.name) return p.name;
  const s = all.sources.find((x) => x.id === p.input);
  return s ? s.display_name : p.id;
};

/** Fills the source list: Calc tables, then Data views (values "view:<id>"). */
async function loadSources(pick) {
  const [ov, dv] = await Promise.all([call('calc_overview'), call('data_state')]);
  if (ov.kind !== 'calc_overview') return;
  store.overview = ov;
  cc.views = dv.kind === 'data' ? dv.pipelines.map((p) => ({ id: p.id, label: viewLabel(p, dv), pivot: p.pivot || null })) : [];
  cc.links = dv.kind === 'data' && dv.relationships.length > 0;
  cc.columns.clear();
  cc.linked.clear();
  const wanted = pick.view ? `view:${pick.view}` : pick.table;
  const select = $('cc-source');
  fill(
    select,
    ov.tables.length || cc.views.length ? null : h('option', { value: '' }, 'No tables or Data views yet'),
    ov.tables.length
      ? h(
          'optgroup',
          { label: 'Calc tables' },
          ov.tables.map((t) => h('option', { value: t.name, selected: t.name === wanted }, `${t.name} (${t.rows} rows)`)),
        )
      : null,
    cc.views.length
      ? h(
          'optgroup',
          { label: 'Data views' },
          cc.views.map((v) => h('option', { value: `view:${v.id}`, selected: `view:${v.id}` === wanted }, v.pivot ? `${v.label} (pivot)` : v.label)),
        )
      : null,
  );
  await renderColumns(pick);
}

/** Columns of linked tables under their headings: [heading, columns]. */
function byTable(fields) {
  const groups = new Map();
  for (const f of fields) groups.set(linkedHeading(f), [...(groups.get(linkedHeading(f)) || []), f]);
  return [...groups];
}

/** The picked source: { table } or { view }, with its columns. */
async function currentSource() {
  const value = $('cc-source').value;
  if (value.startsWith('view:')) {
    const id = value.slice(5);
    const v = cc.views.find((x) => x.id === id);
    if (!v) return null;
    if (!cc.columns.has(id)) {
      const r = await call('data_preview', { pipeline: id, offset: 0, limit: 1 });
      if (r.kind !== 'rows') return { view: id, columns: [], problem: r.message || 'This Data view could not be read.' };
      cc.columns.set(id, r.columns);
      const f = cc.links ? await call('pivot_fields', { from: id }) : null;
      cc.linked.set(id, f && f.kind === 'pivot_fields' ? f.fields.filter((x) => x.table && (x.number || !x.summed)) : []);
    }
    return { view: id, pivot: v.pivot, columns: cc.columns.get(id), linked: cc.linked.get(id) };
  }
  const t = store.overview && store.overview.tables.find((x) => x.name === value);
  return t ? { table: t.name, columns: t.columns } : null;
}

/**
 * Lists the source's columns. `pick` may give `columns` (a selection: the
 * first is the labels when there are two or more) or `category` and
 * `values` (an existing chart, or a pivot's rows and values).
 */
async function renderColumns(pick = {}) {
  const src = await currentSource();
  show($('cc-edit-pivot'), Boolean(src && src.pivot));
  if (!src || src.problem) {
    fill($('cc-col-checks'), h('div', { class: src ? 'preview-warning' : 'muted' }, src ? src.problem : 'Make a table in Tables & Calc, or add data in the Data Panel, then come back.'));
    fill($('cc-category'));
    fill($('cc-live-preview'));
    $('cc-submit-btn').disabled = true;
    return;
  }
  const cols = src.columns;
  let category;
  let values;
  if (pick.values) {
    category = pick.category || '';
    values = pick.values;
  } else {
    const pre = pick.columns && pick.columns.length ? pick.columns : null;
    // First column is the usual category; the rest are values.
    category = pre && pre.length > 1 ? pre[0] : cols[0];
    values = pre ? pre.filter((c) => c !== category) : cols.slice(1, 3);
  }
  const right = new Set(pick.right || []);
  fill(
    $('cc-category'),
    h('option', { value: '', selected: !category }, '(row numbers)'),
    cols.map((c) => h('option', { value: c, selected: c === category }, c)),
    // A label has one value for each row, so none that is summed up.
    byTable((src.linked || []).filter((f) => !f.summed)).map(([label, fields]) =>
      h('optgroup', { label }, fields.map((f) => h('option', { value: f.name, selected: f.name === category }, f.name))),
    ),
  );
  const valueRow = (c) =>
    h(
      'div',
      { class: 'layer-check-row' },
      h('label', null, h('input', { type: 'checkbox', class: 'cc-value', value: c, checked: values.includes(c), onchange: schedule }), ` ${c}`),
      h('label', { class: 'muted cc-right-axis' }, h('input', { type: 'checkbox', class: 'cc-right', value: c, checked: right.has(c), onchange: schedule }), ' right axis'),
    );
  fill(
    $('cc-col-checks'),
    cols.map(valueRow),
    byTable((src.linked || []).filter((f) => f.number)).map(([label, fields]) => [h('div', { class: 'pb-group' }, label), fields.map((f) => valueRow(f.name))]),
  );
  schedule();
}

function schedule() {
  window.clearTimeout(cc.timer);
  cc.timer = window.setTimeout(buildPreview, 200);
}

async function buildPreview() {
  const src = await currentSource();
  const box = $('cc-live-preview');
  $('cc-submit-btn').disabled = true;
  if (!src || src.problem) {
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
  const args = { kind: cc.kind, category_column: category, series_columns: series, skip_totals: skipTotals };
  const r = src.view ? await call('chart_from_view', { view: src.view, ...args }) : await call('chart_from_table', { table: src.table, ...args });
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
  const name = $('cc-name').value.trim();
  if (name) spec.name = name;
  else delete spec.name;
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
  cc.binding = src.view ? { view: src.view } : { table: src.table };
  Object.assign(cc.binding, { category_column: category, series_columns: series.map((s) => s.column) });
  if (skipTotals && r.total_rows > 0) cc.binding.skip_totals = true;
  if (!category) delete cc.binding.category_column;
  $('cc-submit-btn').disabled = false;
}

async function submit() {
  if (!cc.spec) return;
  const btn = $('cc-submit-btn');
  btn.disabled = true;
  // Name and title as typed now, even if the preview has not caught up.
  const spec = { ...cc.spec };
  const name = $('cc-name').value.trim();
  const title = $('cc-title').value.trim();
  if (name) spec.name = name;
  else delete spec.name;
  if (title) spec.title = title;
  else delete spec.title;
  const r = await callInOrder('chart_save', { id: cc.editId || undefined, spec, binding: cc.binding });
  btn.disabled = false;
  if (r.kind !== 'chart_saved') {
    toast(r.message || 'The chart was not saved.', 'error');
    return;
  }
  absorb(await call('state'));
  // Columns of linked tables come through a view made for the chart.
  if (r.view) toast(`The chart reads the new Data view ${r.view}.`);
  const caption = $('cc-caption').value.trim();
  close();
  if (cc.editId) {
    refreshChart(r.id);
    emit('charts-changed', r.id);
    if (!r.view) toast('Chart updated.');
  } else if (cc.keep) {
    emit('charts-changed', r.id);
    if (!r.view) toast('Chart saved. Use Insert into document to place it.');
  } else {
    emit('show-workspace', 'document');
    editorCommands.chart(r.id, caption);
  }
}

async function open(opts = {}) {
  cc.editId = opts.edit || null;
  cc.keep = Boolean(opts.keep);
  cc.spec = null;
  cc.kind = 'bar';
  $('cc-heading').textContent = cc.editId ? 'Edit chart' : 'New chart';
  $('cc-submit-btn').textContent = cc.editId ? 'Update chart' : cc.keep ? 'Save chart' : 'Insert chart';
  $('cc-title').value = '';
  $('cc-name').value = opts.name || '';
  $('cc-caption').value = '';
  show($('cc-caption-row'), !cc.editId && !cc.keep);
  $('cc-labels').checked = false;
  $('cc-skip-totals').checked = true;
  show($('cc-totals-row'), false);
  show($('cc-dos-warning'), false);
  show($('cc-edit-pivot'), false);
  fill($('cc-live-preview'));
  let pick = opts;
  if (cc.editId) {
    // Start from the stored chart: its source, columns, type and details.
    const r = await call('chart_get', { id: cc.editId });
    if (r.kind === 'chart_info') {
      const { spec, binding } = r;
      cc.kind = spec.kind;
      $('cc-title').value = spec.title || '';
      $('cc-name').value = spec.name || '';
      $('cc-labels').checked = Boolean(spec.data_labels);
      if (binding) {
        $('cc-skip-totals').checked = Boolean(binding.skip_totals);
        const right = spec.series.filter((x) => x.axis === 'right').map((x) => x.name);
        pick = { table: binding.table, view: binding.view, category: binding.category_column || '', values: binding.series_columns, right };
      }
    }
  }
  renderThumbs();
  show($('chart-creator-drawer'), true);
  loadSources(pick);
}

function close() {
  show($('chart-creator-drawer'), false);
}

export function initCharts() {
  on('new-chart', (opts) => open(opts || {}));
  on('edit-chart', (id) => open({ edit: id }));
  $('cc-source').addEventListener('change', () => renderColumns());
  $('cc-name').addEventListener('input', schedule);
  $('cc-edit-pivot').addEventListener('click', () => {
    const value = $('cc-source').value;
    if (!value.startsWith('view:')) return;
    close();
    emit('show-workspace', 'data');
    emit('edit-pivot', value.slice(5));
  });
  $('cc-category').addEventListener('change', schedule);
  $('cc-title').addEventListener('input', schedule);
  $('cc-labels').addEventListener('change', schedule);
  $('cc-skip-totals').addEventListener('change', schedule);
  $('cc-submit-btn').addEventListener('click', submit);
  $('cc-cancel').addEventListener('click', close);
  $('cc-close').addEventListener('click', close);
}
