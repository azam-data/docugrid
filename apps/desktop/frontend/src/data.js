// Data Panel: sources, Applied Steps, preview, Send to Calc.
import { call, callInOrder } from './ipc.js';
import { $, h, fill, show, toast } from './dom.js';
import { store, on, emit, absorb } from './store.js';
import { promptText } from './editor.js';

const data = {
  view: null, // DataView
  pipeline: null, // selected pipeline id
  rows: null, // RowsView
  offset: 0,
};
const LIMIT = 50;

async function loadData() {
  const r = await call('data_state');
  if (r.kind !== 'data') return;
  data.view = r;
  if (!data.pipeline || !r.pipelines.some((p) => p.id === data.pipeline)) {
    data.pipeline = r.pipelines.length ? r.pipelines[0].id : null;
    data.offset = 0;
  }
  renderSources();
  renderSteps();
  await loadPreview();
}

function sourceOf(p) {
  return data.view.sources.find((s) => s.id === p.input) || null;
}

function renderSources() {
  const v = data.view;
  const items = v.pipelines.map((p) => {
    const s = sourceOf(p);
    const name = s ? s.display_name : p.input;
    const meta = s
      ? `${s.kind === 'clipboard' ? 'Pasted (this session)' : s.kind.toUpperCase()}${s.file_name ? ` · ${s.file_name}` : ''}${s.readable ? '' : ' · waiting to be allowed'}`
      : 'From another step list';
    return h(
      'div',
      {
        class: `table-nav-item${p.id === data.pipeline ? ' active' : ''}`,
        role: 'button',
        tabindex: '0',
        onclick: () => {
          data.pipeline = p.id;
          data.offset = 0;
          renderSources();
          renderSteps();
          loadPreview();
        },
      },
      h('div', { class: 'nav-item-text' }, h('strong', null, name), h('div', { class: 'tabular muted' }, meta), p.tables.length ? h('div', { class: 'muted' }, `Feeds ${p.tables.join(', ')}`) : null),
      s
        ? h(
            'button',
            {
              class: 'btn-subtle btn-xs',
              type: 'button',
              title: 'Remove this source',
              onclick: async (e) => {
                e.stopPropagation();
                const r = await callInOrder('data_remove_source', { source: s.id });
                if (r.kind === 'error') toast(r.message, 'error');
                else loadData();
              },
            },
            '✕',
          )
        : null,
    );
  });
  fill($('data-source-list'), items.length ? items : h('div', { class: 'muted' }, 'No data yet. Link a file or paste a table.'));
}

// ---------------------------------------------------------------- steps

const col = (name) => ({ kind: 'column', name });
function literal(text) {
  const t = text.trim();
  if (/^-?\d+$/.test(t)) return { kind: 'literal', value: Number(t) };
  if (/^-?\d*\.\d+$/.test(t)) return { kind: 'literal', value: Number(t) };
  if (/^\d{4}-\d{2}-\d{2}$/.test(t)) return { kind: 'literal', value: { date: t } };
  if (t === 'true' || t === 'false') return { kind: 'literal', value: t === 'true' };
  return { kind: 'literal', value: text };
}

function exprText(e) {
  if (!e) return '';
  switch (e.kind) {
    case 'column':
      return `[${e.name}]`;
    case 'literal':
      return e.value && typeof e.value === 'object' ? e.value.date : JSON.stringify(e.value);
    case 'binary':
      return `${exprText(e.left)} ${{ add: '+', sub: '−', mul: '×', div: '÷' }[e.op]} ${exprText(e.right)}`;
    case 'negate':
      return `−${exprText(e.expr)}`;
    case 'call':
      return `${e.function}(…)`;
    default:
      return e.kind;
  }
}

const CMP = { eq: '=', ne: '≠', lt: '<', le: '≤', gt: '>', ge: '≥' };
function condText(c) {
  switch (c.kind) {
    case 'compare':
      return `${exprText(c.left)} ${CMP[c.op]} ${exprText(c.right)}`;
    case 'text':
      return `${exprText(c.expr)} ${c.op.replace('_', ' ')} "${c.text}"`;
    case 'is_null':
      return `${exprText(c.expr)} is ${c.null ? '' : 'not '}empty`;
    case 'in':
      return `${exprText(c.expr)} in list`;
    case 'all':
      return c.conditions ? c.conditions.map(condText).join(' and ') : 'all';
    case 'any':
      return c.conditions ? c.conditions.map(condText).join(' or ') : 'any';
    case 'not':
      return 'not (…)';
    default:
      return c.kind;
  }
}

function stepText(s) {
  switch (s.op) {
    case 'filter':
      return ['Filter rows', condText(s.condition)];
    case 'select':
      return ['Keep columns', s.columns.join(', ')];
    case 'drop':
      return ['Remove columns', s.columns.join(', ')];
    case 'rename':
      return ['Rename', s.renames.map((r) => `${r.from} → ${r.to}`).join(', ')];
    case 'calculated_column':
      return ['Add column', `${s.name} = ${exprText(s.expr)}`];
    case 'group':
      return ['Group', `by ${s.by.join(', ') || '(all)'}: ${s.aggregates.map((a) => `${a.name} = ${a.function}(${a.column || ''})`).join(', ')}`];
    case 'join':
      return ['Merge', `${s.how} with another step list`];
    case 'pivot':
      return ['Pivot', ''];
    case 'distinct':
      return ['Remove duplicates', ''];
    case 'sort':
      return ['Sort', s.by.map((b) => `${b.column}${b.descending ? ' ↓' : ' ↑'}`).join(', ')];
    case 'limit':
      return ['Keep first rows', String(s.count)];
    default:
      return [s.op, ''];
  }
}

function currentPipeline() {
  return data.view && data.view.pipelines.find((p) => p.id === data.pipeline);
}

function renderSteps() {
  const p = currentPipeline();
  const list = $('applied-steps-list');
  if (!p) {
    fill(list, h('div', { class: 'muted' }, 'Pick a source to see its steps.'));
    return;
  }
  const s = sourceOf(p);
  fill(
    list,
    h('div', { class: 'step-card' }, h('span', { class: 'step-num' }, '0'), h('div', null, h('strong', null, 'Source'), h('div', { class: 'muted' }, s ? s.display_name : p.input))),
    p.steps.map((step, i) => {
      const [title, detail] = stepText(step);
      return h(
        'div',
        { class: 'step-card', dataset: { step: i } },
        h('span', { class: 'step-num' }, String(i + 1)),
        h('div', { class: 'step-text' }, h('strong', null, title), detail ? h('div', { class: 'muted' }, detail) : null),
        h('button', { class: 'btn-subtle btn-xs', type: 'button', title: 'Remove this step', onclick: () => setSteps(p.steps.filter((_, j) => j !== i)) }, '✕'),
      );
    }),
  );
}

async function setSteps(steps) {
  const r = await callInOrder('data_set_steps', { pipeline: data.pipeline, steps });
  if (r.kind === 'error') {
    toast(r.message, 'error');
    return false;
  }
  data.view = r;
  data.offset = 0;
  renderSteps();
  loadPreview();
  return true;
}

function columnSelect(id, multiple = false) {
  const cols = data.rows ? data.rows.columns : [];
  return h(
    'select',
    { id, multiple, class: multiple ? 'multi-select' : null, 'aria-label': 'Column' },
    cols.map((c) => h('option', { value: c }, c)),
  );
}

const STEP_FORMS = {
  filter: {
    label: 'Filter rows',
    fields: () => [
      columnSelect('sf-col'),
      h(
        'select',
        { id: 'sf-op', 'aria-label': 'Test' },
        [...Object.entries(CMP), ['contains', 'contains'], ['starts_with', 'starts with'], ['ends_with', 'ends with'], ['empty', 'is empty'], ['not_empty', 'is not empty']].map(([v, l]) => h('option', { value: v }, l)),
      ),
      h('input', { id: 'sf-value', type: 'text', placeholder: 'Value' }),
    ],
    build: () => {
      const c = col($('sf-col').value);
      const op = $('sf-op').value;
      const v = $('sf-value').value;
      if (op === 'empty' || op === 'not_empty') return { op: 'filter', condition: { kind: 'is_null', expr: c, null: op === 'empty' } };
      if (['contains', 'starts_with', 'ends_with'].includes(op)) return { op: 'filter', condition: { kind: 'text', expr: c, op, text: v, case_sensitive: false } };
      return { op: 'filter', condition: { kind: 'compare', left: c, op, right: literal(v) } };
    },
  },
  select: {
    label: 'Keep columns',
    fields: () => [columnSelect('sf-cols', true)],
    build: () => ({ op: 'select', columns: [...$('sf-cols').selectedOptions].map((o) => o.value) }),
  },
  drop: {
    label: 'Remove columns',
    fields: () => [columnSelect('sf-cols', true)],
    build: () => ({ op: 'drop', columns: [...$('sf-cols').selectedOptions].map((o) => o.value) }),
  },
  rename: {
    label: 'Rename a column',
    fields: () => [columnSelect('sf-col'), h('input', { id: 'sf-value', type: 'text', placeholder: 'New name' })],
    build: () => ({ op: 'rename', renames: [{ from: $('sf-col').value, to: $('sf-value').value.trim() }] }),
  },
  calculated_column: {
    label: 'Add a calculated column',
    fields: () => [
      h('input', { id: 'sf-name', type: 'text', placeholder: 'New column name' }),
      columnSelect('sf-col'),
      h('select', { id: 'sf-op', 'aria-label': 'Operation' }, [['add', '+'], ['sub', '−'], ['mul', '×'], ['div', '÷']].map(([v, l]) => h('option', { value: v }, l))),
      h('input', { id: 'sf-value', type: 'text', placeholder: 'Number or [Column]' }),
    ],
    build: () => {
      const raw = $('sf-value').value.trim();
      const m = /^\[(.+)\]$/.exec(raw);
      return {
        op: 'calculated_column',
        name: $('sf-name').value.trim(),
        expr: { kind: 'binary', op: $('sf-op').value, left: col($('sf-col').value), right: m ? col(m[1]) : literal(raw) },
      };
    },
  },
  group: {
    label: 'Group and summarise',
    fields: () => [
      h('label', { class: 'panel-label' }, 'Group by'),
      columnSelect('sf-cols', true),
      h(
        'select',
        { id: 'sf-op', 'aria-label': 'Summary' },
        ['sum', 'average', 'count', 'count_distinct', 'min', 'max', 'median'].map((f) => h('option', { value: f }, f.replace('_', ' '))),
      ),
      columnSelect('sf-col'),
      h('input', { id: 'sf-name', type: 'text', placeholder: 'Result column name' }),
    ],
    build: () => {
      const fn = $('sf-op').value;
      const agg = { name: $('sf-name').value.trim() || `${fn}_${$('sf-col').value}`, function: fn };
      if (fn !== 'count') agg.column = $('sf-col').value;
      return { op: 'group', by: [...$('sf-cols').selectedOptions].map((o) => o.value), aggregates: [agg] };
    },
  },
  sort: {
    label: 'Sort',
    fields: () => [columnSelect('sf-col'), h('label', { class: 'check-row' }, h('input', { id: 'sf-desc', type: 'checkbox' }), ' Largest first')],
    build: () => ({ op: 'sort', by: [{ column: $('sf-col').value, descending: $('sf-desc').checked }] }),
  },
  limit: {
    label: 'Keep the first rows',
    fields: () => [h('input', { id: 'sf-value', type: 'number', min: '1', value: '100' })],
    build: () => ({ op: 'limit', count: Math.max(1, Number($('sf-value').value) || 1) }),
  },
  distinct: { label: 'Remove duplicate rows', fields: () => [], build: () => ({ op: 'distinct' }) },
};

function openStepForm(kind) {
  const form = STEP_FORMS[kind];
  if (!form || !currentPipeline()) return;
  $('step-form-title').textContent = form.label;
  fill($('step-form-fields'), form.fields());
  show($('step-form'), true);
  $('step-form-add').onclick = async () => {
    const step = form.build();
    if (await setSteps([...currentPipeline().steps, step])) show($('step-form'), false);
  };
}

// ---------------------------------------------------------------- preview

async function loadPreview() {
  const grid = $('duckdb-grid-container');
  const p = currentPipeline();
  if (!p) {
    $('duckdb-row-header').textContent = '';
    fill(grid, h('div', { class: 'empty-state' }, 'Link a CSV, Parquet or Excel file, or paste a table, to start.'));
    return;
  }
  const s = sourceOf(p);
  if (s && !s.readable) {
    $('duckdb-row-header').textContent = 'Waiting to be allowed';
    fill(grid, h('div', { class: 'empty-state' }, `${s.display_name} is a linked file. Allow it in the Trust Banner above before it is read.`));
    return;
  }
  $('duckdb-row-header').textContent = 'Loading…';
  const r = await call('data_preview', { pipeline: p.id, offset: data.offset, limit: LIMIT });
  if (r.kind !== 'rows') {
    data.rows = null;
    $('duckdb-row-header').textContent = '';
    fill(grid, h('div', { class: 'preview-warning' }, r.message || 'This step list could not run.'));
    return;
  }
  data.rows = r;
  $('duckdb-row-header').textContent = `${r.total.toLocaleString()} rows · showing ${r.total ? r.offset + 1 : 0}–${r.offset + r.rows.length}`;
  fill(
    grid,
    h(
      'table',
      { class: 'excel-grid', 'aria-label': 'Data preview' },
      h('thead', null, h('tr', null, r.columns.map((c, i) => h('th', { title: r.types[i] }, c, h('div', { class: 'col-type' }, r.types[i]))))),
      h(
        'tbody',
        null,
        r.rows.map((row) => h('tr', null, row.map((v, i) => h('td', { class: /INT|DOUBLE|DECIMAL|FLOAT|BIGINT/i.test(r.types[i]) ? 'num' : null }, v === null ? '' : v)))),
      ),
    ),
    h(
      'div',
      { class: 'grid-pager' },
      h('button', { class: 'btn-subtle', type: 'button', disabled: r.offset === 0, onclick: () => pageRows(-LIMIT) }, '← Previous'),
      h('button', { class: 'btn-subtle', type: 'button', disabled: r.offset + r.rows.length >= r.total, onclick: () => pageRows(LIMIT) }, 'Next →'),
    ),
  );
}

function pageRows(delta) {
  data.offset = Math.max(0, data.offset + delta);
  loadPreview();
}

// ---------------------------------------------------------------- actions

async function addFile(format) {
  const r = await callInOrder('data_add_file', { format });
  if (r.kind === 'error') toast(r.message, 'error');
  else if (r.kind === 'data') {
    data.view = r;
    data.pipeline = r.pipelines.length ? r.pipelines[r.pipelines.length - 1].id : null;
    data.offset = 0;
    absorb(await call('state'));
    renderSources();
    renderSteps();
    loadPreview();
  }
}

async function pasteData() {
  const name = $('paste-name').value.trim() || 'Pasted table';
  const text = $('paste-text').value;
  if (!text.trim()) return;
  const r = await callInOrder('data_paste', { name, text });
  if (r.kind === 'error') {
    $('paste-error').textContent = r.message;
    return;
  }
  show($('modal-paste'), false);
  $('paste-text').value = '';
  data.view = r;
  data.pipeline = r.pipelines.length ? r.pipelines[r.pipelines.length - 1].id : null;
  data.offset = 0;
  renderSources();
  renderSteps();
  loadPreview();
}

function sendToCalc(thenChart = false) {
  const p = currentPipeline();
  if (!p) return;
  const s = sourceOf(p);
  const suggestion = (p.tables[0] || (s ? s.display_name : 'Data')).replace(/\.[a-z]+$/i, '').replace(/[^A-Za-z0-9_]+/g, '_').replace(/^(\d)/, 'T$1');
  promptText('Calc table name', suggestion, async (table) => {
    if (!table) return;
    const r = await callInOrder('data_send_to_calc', { pipeline: p.id, table });
    if (r.kind === 'too_many_rows') {
      $('row-guard-msg').textContent = `This step list gives ${r.rows.toLocaleString()} rows. Calc tables hold up to ${r.limit.toLocaleString()} rows so the report stays fast. Add a Group, Filter or Keep first rows step to bring it under the limit, then send it again.`;
      show($('modal-row-guard'), true);
      return;
    }
    if (r.kind === 'error') {
      toast(r.message, 'error');
      return;
    }
    toast(`Sent ${r.rows.toLocaleString()} rows to Calc table ${r.table}.`);
    absorb(await call('state'));
    emit('calc-changed');
    loadData();
    if (thenChart) emit('new-chart', { table: r.table });
  });
}

export function initData() {
  on('workspace', (name) => {
    if (name === 'data') loadData();
  });
  on('data-changed', () => {
    if (store.workspace === 'data') loadData();
  });
  on('document-loaded', () => {
    data.pipeline = null;
    data.view = null;
  });
  for (const btn of document.querySelectorAll('[data-add-source]')) {
    btn.addEventListener('click', () => addFile(btn.dataset.addSource));
  }
  $('btn-paste-data').addEventListener('click', () => {
    $('paste-error').textContent = '';
    show($('modal-paste'), true);
    $('paste-text').focus();
  });
  $('paste-ok').addEventListener('click', pasteData);
  $('btn-send-to-calc').addEventListener('click', () => sendToCalc(false));
  $('btn-chart-from-data').addEventListener('click', () => sendToCalc(true));
  $('step-add').addEventListener('change', (e) => {
    openStepForm(e.target.value);
    e.target.value = '';
  });
  $('step-form-cancel').addEventListener('click', () => show($('step-form'), false));
}
