// Data Panel: sources, Applied Steps, preview, Send to Calc.
import { call, callInOrder } from './ipc.js';
import { $, h, fill, show, toast } from './dom.js';
import { store, on, emit, absorb } from './store.js';
import { promptText } from './editor.js';
import { detectedType, sampleValues, pickedSteps } from './pickcols.js';
import { sqlEditor } from './sqledit.js';
import { formatSql, tablesIn } from './sqltext.js';
import { settingNames } from './settingsmodel.js';
import { checkText, linkedHeading, relatedNames, suggestPair, usableLinks } from './relations.js';

const data = {
  view: null, // DataView
  pipeline: null, // selected pipeline id
  rows: null, // RowsView
  offset: 0,
  upto: null, // steps shown in the preview; null for all
  joinColumns: null, // the other side's columns while a Merge form is open
};
const LIMIT = 50;
// Set when this page is a pop-out editor window (part 4b-7c): the editor
// fills the window, with no Cancel or Close button.
let page = null;

async function loadData() {
  const r = await call('data_state');
  if (r.kind !== 'data') return;
  data.view = r;
  if (!data.pipeline || !r.pipelines.some((p) => p.id === data.pipeline)) {
    data.pipeline = r.pipelines.length ? r.pipelines[0].id : null;
    data.offset = 0;
    data.upto = null;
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
    const name = pipelineLabel(p);
    const from = !s && data.view.pipelines.find((x) => x.id === p.input);
    const meta = s
      ? `${s.kind === 'clipboard' ? 'Pasted (this session)' : s.kind === 'snapshot' ? 'SQL table (saved in this file)' : s.kind === 'sql_view' ? 'SQL view (saved in this file)' : s.kind.toUpperCase()}${s.file_name ? ` · ${s.file_name}` : ''}${s.readable ? '' : ' · waiting to be allowed'}`
      : `View of ${from ? pipelineLabel(from) : 'another step list'}`;
    return h(
      'div',
      {
        class: `table-nav-item${p.id === data.pipeline ? ' active' : ''}`,
        role: 'button',
        tabindex: '0',
        onclick: () => {
          data.pipeline = p.id;
          data.offset = 0;
          data.upto = null;
          show($('step-form'), false);
          renderSources();
          renderSteps();
          loadPreview();
        },
      },
      h('div', { class: 'nav-item-text' }, h('strong', null, name), h('div', { class: 'tabular muted' }, meta), p.tables.length ? h('div', { class: 'muted' }, `Feeds ${p.tables.join(', ')}`) : null),
      s || p.name
        ? h(
            'button',
            {
              class: 'btn-subtle btn-xs',
              type: 'button',
              title: s ? 'Remove this source' : 'Remove this view',
              'aria-label': s ? `Remove ${name}` : `Remove the view ${name}`,
              onclick: async (e) => {
                e.stopPropagation();
                const r = await callInOrder('data_remove_source', { source: s ? s.id : p.id });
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
/** A typed value from what someone typed: number, date, true/false or text. */
function value(text) {
  const t = String(text).trim();
  if (/^-?\d+$/.test(t)) return Number(t);
  if (/^-?\d*\.\d+$/.test(t)) return Number(t);
  if (/^\d{4}-\d{2}-\d{2}$/.test(t)) return { date: t };
  if (t === 'true' || t === 'false') return t === 'true';
  return String(text);
}
const settingValue = (name) => ({ kind: 'setting', name });
const literal = (text) => ({ kind: 'literal', value: value(text) });
const valueText = (v) => (v === null ? '' : v && typeof v === 'object' ? v.date : String(v));

const FUNCTION_LABELS = {
  year: 'Year',
  month: 'Month number',
  day: 'Day',
  quarter: 'Quarter',
  month_end: 'Month end',
  month_name: 'Month name',
  weekday_name: 'Weekday name',
  upper: 'UPPER CASE',
  lower: 'lower case',
  trim: 'Trim spaces',
  length: 'Length',
  extract_pattern: 'Extract a pattern',
  week_start: 'Start of the week',
};

function exprText(e) {
  if (!e) return '';
  switch (e.kind) {
    case 'column':
      return `[${e.name}]`;
    case 'literal':
      return e.value && typeof e.value === 'object' ? e.value.date : JSON.stringify(e.value);
    case 'setting':
      return `setting ${e.name}`;
    case 'binary':
      return `${exprText(e.left)} ${{ add: '+', sub: '−', mul: '×', div: '÷' }[e.op]} ${exprText(e.right)}`;
    case 'negate':
      return `−${exprText(e.expr)}`;
    case 'call':
      return `${FUNCTION_LABELS[e.function] || e.function}(${e.args.map(exprText).join(', ')})`;
    default:
      return e.kind;
  }
}

const CMP = { eq: '=', ne: '≠', lt: '<', le: '≤', gt: '>', ge: '≥' };
const TEXT_OPS = { contains: 'contains', starts_with: 'starts with', ends_with: 'ends with', matches_pattern: 'matches pattern' };
function condText(c) {
  switch (c.kind) {
    case 'compare':
      return `${exprText(c.left)} ${CMP[c.op]} ${exprText(c.right)}`;
    case 'text':
      return `${exprText(c.expr)} ${TEXT_OPS[c.op] || c.op} "${c.text}"`;
    case 'is_null':
      return `${exprText(c.expr)} is ${c.null ? '' : 'not '}empty`;
    case 'in':
      return `${exprText(c.expr)} is ${c.values.slice(0, 4).map(valueText).join(', ')}${c.values.length > 4 ? '…' : ''}`;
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

const JOIN_KINDS = {
  inner: 'Only matching rows',
  left: 'All rows here, matches from the other',
  right: 'All rows from the other',
  full: 'All rows from both',
  asof: 'Nearest earlier match',
};
const TYPES = { number: 'Decimal number', whole: 'Whole number', text: 'Text', date: 'Date', true_false: 'True or false' };
const WINDOWS = {
  running_total: 'Running total',
  rank: 'Rank',
  row_number: 'Row number',
  percent_of_total: 'Share of total',
  previous: 'Previous row’s value',
  next: 'Next row’s value',
};
const AGGREGATES = ['sum', 'average', 'count', 'count_distinct', 'min', 'max', 'median', 'standard_deviation', 'variance', 'product', 'first', 'last'];
const TOTALS = { none: 'No totals', grand: 'Grand total row', subtotals: 'Subtotals and grand total' };
/** How a pivot table stands in the report. */
const FORMS = { tabular: 'Tabular: a column for each field', outline: 'Outline: a row for each group’s name', compact: 'Compact: all labels in one column' };
/** The order of a step's rows and what it keeps stay in its form while its row fields do. */
function keepArrange(step, old, rows) {
  const named = [...(old?.arrange?.order || []), ...(old?.arrange?.keep || [])].map((x) => x.field);
  if (named.length && named.every((f) => rows.includes(f))) step.arrange = old.arrange;
}
/** What a Group or Pivot step says of its totals and its order. */
const totalsText = (s) =>
  [s.totals && s.totals !== 'none' ? TOTALS[s.totals] + (s.subtotals_on_top ? ', subtotals on top' : '') : '', s.total_names && s.total_names.length ? 'Total column' : '', s.arrange?.order ? 'in an order of its own' : '', s.arrange?.keep ? 'some labels left out' : '']
    .filter(Boolean)
    .map((t) => ` · ${t}`)
    .join('');

function inputName(input) {
  if (!input || !data.view) return 'another source';
  const id = input.pipeline || input.source;
  const p = data.view.pipelines.find((x) => x.id === id);
  if (p && p.name) return p.name;
  const s = data.view.sources.find((x) => x.id === (p ? p.input : id));
  return s ? s.display_name : id;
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
    case 'group': {
      const totals = totalsText(s);
      return ['Group', `by ${s.by.join(', ') || '(all)'}: ${s.aggregates.map((a) => `${a.name} = ${a.function}(${a.column || ''})`).join(', ')}${totals}`];
    }
    case 'join':
      return ['Merge', `${JOIN_KINDS[s.how] || s.how} · ${inputName(s.right)} on ${s.on.map((k) => (k.left === k.right ? k.left : `${k.left} = ${k.right}`)).join(', ')}`];
    case 'related': {
      // The last link leads to the table.
      const last = (s.then || []).at(-1) || s;
      const r = data.view && (data.view.relationships || []).find((x) => x.id === last.relationship);
      const from = r ? ` from ${inputName({ pipeline: last.reverse ? r.many : r.one })}` : ' (the link is gone)';
      return ['Related columns', `${s.columns.map((c) => c.as).join(', ')}${from}`];
    }
    case 'append':
      return ['Append', inputName(s.right)];
    case 'pivot':
      return [
        'Pivot',
        `${s.pivot_column} → ${s.values.map((v) => v.as).join(', ')} (${s.function}${s.column ? ` of ${s.column}` : ''}${s.measures && s.measures.length ? ` and ${s.measures.length} more` : ''})${totalsText(s)}`,
      ];
    case 'unpivot':
      return ['Unpivot', `${s.columns.join(', ')} → ${s.name}, ${s.value}`];
    case 'change_type':
      return ['Change type', `${s.columns.join(', ')} → ${TYPES[s.to] || s.to}`];
    case 'fill_down':
      return ['Fill down', s.columns.join(', ')];
    case 'split_column':
      return ['Split', `${s.column} at "${s.separator}" → ${s.into.join(', ')}`];
    case 'replace_values':
      return ['Replace', `${s.columns.join(', ')}: ${s.find === null ? '(empty)' : valueText(s.find)} → ${s.replace === null ? '(empty)' : valueText(s.replace)}`];
    case 'window':
      return [WINDOWS[s.function] || 'Calculation', `${s.name}${s.column ? ` from ${s.column}` : ''}${s.partition_by.length ? ` within ${s.partition_by.join(', ')}` : ''}`];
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

/** Positions of switched-off steps after a list change. */
function moveOff(off, map) {
  return off.map(map).filter((j) => j !== null);
}

function stepButton(label, title, run, disabled = false) {
  return h(
    'button',
    {
      class: 'btn-subtle btn-xs',
      type: 'button',
      title,
      'aria-label': title,
      disabled,
      onclick: (e) => {
        e.stopPropagation();
        run();
      },
    },
    label,
  );
}

function renderSteps() {
  const p = currentPipeline();
  const list = $('applied-steps-list');
  show($('btn-edit-pivot'), Boolean(p && p.pivot));
  if (!p) {
    fill(list, h('div', { class: 'muted' }, 'Pick a source to see its steps.'));
    return;
  }
  const s = sourceOf(p);
  const off = p.off || [];
  const n = p.steps.length;
  const at = data.upto === null ? n : data.upto;
  const source = h(
    'div',
    { class: `step-card${at === 0 && n ? ' at' : ''}`, role: 'button', tabindex: '0', title: 'Show the rows before any step', onclick: () => previewAt(0) },
    h('span', { class: 'step-num' }, '0'),
    h('div', { class: 'step-text' }, h('strong', null, 'Source'), h('div', { class: 'muted' }, s ? s.display_name : p.input)),
  );
  fill(
    list,
    source,
    p.steps.map((step, i) => {
      const [title, detail] = stepText(step);
      const isOff = off.includes(i);
      const detailEl = h('div', { class: 'muted' }, detail);
      const card = h(
        'div',
        {
          class: `step-card${isOff ? ' off' : ''}${at === i + 1 && at !== n ? ' at' : ''}`,
          dataset: { step: i },
          role: 'button',
          tabindex: '0',
          title: 'Show the rows after this step',
          onclick: () => previewAt(i + 1),
        },
        h('span', { class: 'step-num' }, String(i + 1)),
        h('div', { class: 'step-text' }, h('strong', null, title, isOff ? ' (off)' : ''), detail ? detailEl : null),
        h(
          'div',
          { class: 'step-actions' },
          stepButton('↑', 'Move up', () => moveStep(i, -1), i === 0),
          stepButton('↓', 'Move down', () => moveStep(i, 1), i === n - 1),
          stepButton(isOff ? '▶' : '⏸', isOff ? 'Switch on' : 'Switch off', () => toggleStep(i)),
          STEP_FORMS[step.op] ? stepButton('✎', 'Edit this step', () => openStepForm(step.op, i)) : null,
          stepButton('✕', 'Remove this step', () => removeStep(i)),
        ),
      );
      if (step.op === 'join' && !isOff) joinSummary(i, detailEl, detail);
      return card;
    }),
  );
}

/** "12 of 15 rows found a match", under a Merge step. */
async function joinSummary(i, el, detail) {
  const r = await call('data_join_summary', { pipeline: data.pipeline, step: i });
  if (r.kind !== 'join_summary') return;
  const missed = r.left_rows - r.matched_rows;
  el.textContent = `${detail} · ${r.matched_rows.toLocaleString()} of ${r.left_rows.toLocaleString()} rows matched${missed > 0 ? `, ${missed.toLocaleString()} did not` : ''}`;
}

function previewAt(upto) {
  const p = currentPipeline();
  data.upto = !p || upto >= p.steps.length ? null : upto;
  data.offset = 0;
  renderSteps();
  loadPreview();
}

async function setSteps(steps, off = currentPipeline()?.off || []) {
  const r = await callInOrder('data_set_steps', { pipeline: data.pipeline, steps, off });
  if (r.kind === 'error') {
    toast(r.message, 'error');
    return false;
  }
  data.view = r;
  data.offset = 0;
  data.upto = null;
  renderSources();
  renderSteps();
  loadPreview();
  return true;
}

function removeStep(i) {
  const p = currentPipeline();
  setSteps(
    p.steps.filter((_, j) => j !== i),
    moveOff(p.off || [], (j) => (j === i ? null : j > i ? j - 1 : j)),
  );
}

function moveStep(i, d) {
  const p = currentPipeline();
  const k = i + d;
  if (k < 0 || k >= p.steps.length) return;
  const steps = p.steps.slice();
  [steps[i], steps[k]] = [steps[k], steps[i]];
  setSteps(steps, moveOff(p.off || [], (j) => (j === i ? k : j === k ? i : j)));
}

function toggleStep(i) {
  const p = currentPipeline();
  const off = p.off || [];
  setSteps(p.steps, off.includes(i) ? off.filter((j) => j !== i) : [...off, i]);
}

// ----- form parts

function option(value, label, selected) {
  return h('option', { value, selected: Boolean(selected) }, label);
}

function columnSelect(id, multiple = false, chosen = [], cols = data.rows ? data.rows.columns : [], label = 'Column') {
  const pick = Array.isArray(chosen) ? chosen : [chosen];
  return h(
    'select',
    { id, multiple, class: multiple ? 'multi-select' : null, 'aria-label': label },
    cols.map((c) => option(c, c, pick.includes(c))),
  );
}

function choice(id, entries, chosen, label) {
  return h('select', { id, 'aria-label': label }, Object.entries(entries).map(([v, l]) => option(v, l, v === chosen)));
}

/** A list to compare with a document setting in place of `other`; nothing
 * while no document has one. `picked` is told of the choice. */
function settingSelect(id, chosen, other, picked) {
  const names = settingNames(store.state, chosen);
  if (!names.length) return null;
  const is = (name) => name.toLowerCase() === chosen.toLowerCase();
  return h(
    'select',
    { id, 'aria-label': 'Compare with', title: 'A document setting gives each document of the file its own rows', onchange: (e) => picked(e.target.value) },
    option('', `Compare with ${other}`, !chosen),
    names.map((name) => option(name, `Setting: ${name}`, is(name))),
  );
}

function textBox(id, placeholder, v = '', type = 'text') {
  const el = h('input', { id, type, placeholder, 'aria-label': placeholder });
  el.value = v;
  return el;
}

function caption(text) {
  return h('span', { class: 'panel-label' }, text);
}

const chosenCols = (id) => [...$(id).selectedOptions].map((o) => o.value);

function otherPipelines() {
  return data.view.pipelines.filter((p) => p.id !== data.pipeline);
}

function pipelineSelect(id, chosen) {
  const others = otherPipelines();
  return h(
    'select',
    { id, 'aria-label': 'Other source' },
    others.length ? others.map((p) => option(p.id, inputName({ pipeline: p.id }), p.id === chosen)) : option('', 'Add another source first'),
  );
}

/** Column names of another step list, for Merge. */
async function columnsOf(pipeline) {
  if (!pipeline) return [];
  const r = await call('data_preview', { pipeline, offset: 0, limit: 1 });
  return r.kind === 'rows' ? r.columns : [];
}

// ----- the forms

const STEP_FORMS = {
  filter: {
    label: 'Filter rows',
    fields: (s) => {
      const c = s && s.condition;
      let column = '';
      let op = 'eq';
      let v = '';
      const setting = c?.right?.kind === 'setting' ? c.right.name : '';
      if (c && c.kind === 'compare' && c.left.kind === 'column') [column, op, v] = [c.left.name, c.op, valueText(c.right.value ?? '')];
      else if (c && c.kind === 'text' && c.expr.kind === 'column') [column, op, v] = [c.expr.name, c.op, c.text];
      else if (c && c.kind === 'is_null' && c.expr.kind === 'column') [column, op] = [c.expr.name, c.null ? 'empty' : 'not_empty'];
      const test = choice('sf-op', { ...CMP, ...TEXT_OPS, empty: 'is empty', not_empty: 'is not empty' }, op, 'Test');
      const typed = textBox('sf-value', 'Value, or a pattern such as ^BR-\\d+', v);
      const settings = settingSelect('sf-setting', setting, 'the value typed here', () => match());
      // A setting takes the place of the typed value, in a comparison only.
      const match = () => {
        if (!settings) return;
        show(settings, test.value in CMP);
        show(typed, !(test.value in CMP && settings.value));
      };
      test.addEventListener('change', match);
      match();
      return [columnSelect('sf-col', false, column), test, typed, settings];
    },
    build: () => {
      const c = col($('sf-col').value);
      const op = $('sf-op').value;
      const v = $('sf-value').value;
      if (op === 'empty' || op === 'not_empty') return { op: 'filter', condition: { kind: 'is_null', expr: c, null: op === 'empty' } };
      if (TEXT_OPS[op]) return { op: 'filter', condition: { kind: 'text', expr: c, op, text: v, case_sensitive: false } };
      const setting = $('sf-setting')?.value;
      return { op: 'filter', condition: { kind: 'compare', left: c, op, right: setting ? settingValue(setting) : literal(v) } };
    },
  },
  select: {
    label: 'Keep columns',
    fields: (s) => [columnSelect('sf-cols', true, s ? s.columns : [])],
    build: () => ({ op: 'select', columns: chosenCols('sf-cols') }),
  },
  drop: {
    label: 'Remove columns',
    fields: (s) => [columnSelect('sf-cols', true, s ? s.columns : [])],
    build: () => ({ op: 'drop', columns: chosenCols('sf-cols') }),
  },
  rename: {
    label: 'Rename a column',
    fields: (s) => [columnSelect('sf-col', false, s ? s.renames[0].from : ''), textBox('sf-value', 'New name', s ? s.renames[0].to : '')],
    build: () => ({ op: 'rename', renames: [{ from: $('sf-col').value, to: $('sf-value').value.trim() }] }),
  },
  calculated_column: {
    label: 'Add a calculated column',
    fields: (s) => {
      const e = s && s.expr;
      let column = '';
      let how = 'add';
      let v = '';
      if (e && e.kind === 'binary' && e.left.kind === 'column') {
        [column, how] = [e.left.name, e.op];
        v = e.right.kind === 'column' ? `[${e.right.name}]` : valueText(e.right.value);
      } else if (e && e.kind === 'call' && e.args[0] && e.args[0].kind === 'column') {
        [column, how] = [e.args[0].name, e.function];
        if (e.args[1]) v = valueText(e.args[1].value);
      }
      return [
        textBox('sf-name', 'New column name', s ? s.name : ''),
        columnSelect('sf-col', false, column),
        choice('sf-op', { add: '+', sub: '−', mul: '×', div: '÷', ...FUNCTION_LABELS }, how, 'Calculation'),
        textBox('sf-value', 'Number, [Column] or pattern', v),
      ];
    },
    build: () => {
      const how = $('sf-op').value;
      const raw = $('sf-value').value.trim();
      const name = $('sf-name').value.trim();
      const c = col($('sf-col').value);
      if (FUNCTION_LABELS[how]) {
        const args = how === 'extract_pattern' ? [c, { kind: 'literal', value: raw }] : [c];
        return { op: 'calculated_column', name, expr: { kind: 'call', function: how, args } };
      }
      const m = /^\[(.+)\]$/.exec(raw);
      return { op: 'calculated_column', name, expr: { kind: 'binary', op: how, left: c, right: m ? col(m[1]) : literal(raw) } };
    },
  },
  group: {
    label: 'Group and summarise',
    fields: (s) => {
      const a = s && s.aggregates[0];
      return [
        caption('Group by'),
        columnSelect('sf-cols', true, s ? s.by : []),
        caption('Summary'),
        choice('sf-op', Object.fromEntries([...AGGREGATES, ...(a && a.function === 'formula' ? ['formula'] : [])].map((f) => [f, f.replaceAll('_', ' ')])), a ? a.function : 'sum', 'Summary'),
        columnSelect('sf-col', false, a ? a.column || '' : ''),
        textBox('sf-name', 'Result column name', a ? a.name : ''),
        choice('sf-totals', TOTALS, s ? s.totals || 'none' : 'none', 'Totals'),
      ];
    },
    build: (s) => {
      const fn = $('sf-op').value;
      const agg = { name: $('sf-name').value.trim() || `${fn}_${$('sf-col').value}`, function: fn };
      if (fn === 'formula') agg.column = s.aggregates[0].column;
      else if (fn !== 'count') agg.column = $('sf-col').value;
      const step = { op: 'group', by: chosenCols('sf-cols'), aggregates: [agg, ...(s ? s.aggregates.slice(1) : [])] };
      if ($('sf-totals').value !== 'none') step.totals = $('sf-totals').value;
      if (step.totals === 'subtotals' && s && s.subtotals_on_top) step.subtotals_on_top = true;
      if (s && s.calculated) step.calculated = s.calculated;
      keepArrange(step, s, step.by);
      return step;
    },
  },
  sort: {
    label: 'Sort',
    fields: (s) => [
      columnSelect('sf-col', false, s ? s.by[0].column : ''),
      h('label', { class: 'check-row' }, h('input', { id: 'sf-desc', type: 'checkbox', checked: Boolean(s && s.by[0].descending) }), ' Largest first'),
    ],
    build: () => ({ op: 'sort', by: [{ column: $('sf-col').value, descending: $('sf-desc').checked }] }),
  },
  limit: {
    label: 'Keep the first rows',
    fields: (s) => [textBox('sf-value', 'Rows', s ? String(s.count) : '100', 'number')],
    build: () => ({ op: 'limit', count: Math.max(1, Number($('sf-value').value) || 1) }),
  },
  distinct: { label: 'Remove duplicate rows', fields: () => [], build: () => ({ op: 'distinct' }) },
  fill_down: {
    label: 'Fill down empty cells',
    fields: (s) => [caption('Each empty cell takes the value above it'), columnSelect('sf-cols', true, s ? s.columns : [])],
    build: () => ({ op: 'fill_down', columns: chosenCols('sf-cols') }),
  },
  replace_values: {
    label: 'Replace values',
    fields: (s) => [
      columnSelect('sf-cols', true, s ? s.columns : []),
      textBox('sf-find', 'Find (leave empty for empty cells)', s ? valueText(s.find) : ''),
      textBox('sf-replace', 'Replace with (empty for an empty cell)', s ? valueText(s.replace) : ''),
    ],
    build: () => {
      const f = $('sf-find').value;
      const r = $('sf-replace').value;
      return { op: 'replace_values', columns: chosenCols('sf-cols'), find: f === '' ? null : value(f), replace: r === '' ? null : value(r) };
    },
  },
  change_type: {
    label: 'Change type',
    fields: (s) => [columnSelect('sf-cols', true, s ? s.columns : []), choice('sf-type', TYPES, s ? s.to : 'number', 'New type')],
    build: () => ({ op: 'change_type', columns: chosenCols('sf-cols'), to: $('sf-type').value }),
  },
  split_column: {
    label: 'Split a column',
    fields: (s) => [
      columnSelect('sf-col', false, s ? s.column : ''),
      textBox('sf-sep', 'Separator, such as , or -', s ? s.separator : ','),
      textBox('sf-into', 'New column names, separated by commas', s ? s.into.join(', ') : ''),
    ],
    build: () => {
      const c = $('sf-col').value;
      const names = $('sf-into').value.split(',').map((x) => x.trim()).filter(Boolean);
      return { op: 'split_column', column: c, separator: $('sf-sep').value, into: names.length ? names : [`${c}_1`, `${c}_2`] };
    },
  },
  window: {
    label: 'Running total, rank…',
    fields: (s) => {
      const o = s && s.order_by[0];
      return [
        choice('sf-fn', WINDOWS, s ? s.function : 'running_total', 'Calculation'),
        textBox('sf-name', 'New column name', s ? s.name : ''),
        caption('Of the column'),
        columnSelect('sf-col', false, s ? s.column || '' : ''),
        caption('In the order of'),
        columnSelect('sf-order', false, o ? o.column : ''),
        h('label', { class: 'check-row' }, h('input', { id: 'sf-desc', type: 'checkbox', checked: Boolean(o && o.descending) }), ' Largest first'),
        caption('Start again for each (optional)'),
        columnSelect('sf-cols', true, s ? s.partition_by : []),
      ];
    },
    build: () => {
      const fn = $('sf-fn').value;
      const step = {
        op: 'window',
        name: $('sf-name').value.trim() || WINDOWS[fn],
        function: fn,
        partition_by: chosenCols('sf-cols'),
        order_by: fn === 'percent_of_total' ? [] : [{ column: $('sf-order').value, descending: $('sf-desc').checked }],
      };
      if (fn !== 'rank' && fn !== 'row_number') step.column = $('sf-col').value;
      return step;
    },
  },
  join: {
    label: 'Merge with another source',
    wide: true,
    fields: (s) => {
      const right = s ? s.right.pipeline || s.right.source : otherPipelines()[0]?.id;
      const keys = h('div', { id: 'sf-keys', class: 'step-form-fields' });
      const bring = h('div', { id: 'sf-bring' });
      const addKey = (l = '', r = '') => {
        if (keys.children.length >= 8) return;
        keys.append(
          h(
            'div',
            { class: 'key-row' },
            columnSelect('', false, l, undefined, 'Column here'),
            h('span', null, '='),
            columnSelect('', false, r, data.joinColumns || [], 'Column there'),
          ),
        );
      };
      const load = async (id, first) => {
        data.joinColumns = await columnsOf(id);
        const kept = first && s ? s.on : [...keys.children].map((row) => ({ left: row.children[0].value, right: '' }));
        keys.replaceChildren();
        for (const k of kept.length ? kept : [{ left: '', right: '' }]) {
          addKey(k.left, k.right || (data.joinColumns.includes(k.left) ? k.left : ''));
        }
        const brought = first && s ? s.columns.map((c) => c.column) : [];
        fill(bring, caption('Columns to bring in (leave none ticked for all)'), columnSelect('sf-bring-cols', true, brought, data.joinColumns, 'Columns to bring in'));
      };
      const rightSel = pipelineSelect('sf-right', right);
      rightSel.addEventListener('change', () => load(rightSel.value, false));
      load(right, true);
      return [
        caption('Merge with'),
        rightSel,
        choice('sf-how', JOIN_KINDS, s ? s.how : 'left', 'Which rows'),
        caption('Match on (for nearest earlier, the last pair is the date or number)'),
        keys,
        h('button', { class: 'btn-subtle btn-xs', type: 'button', onclick: () => addKey() }, '+ Another match column'),
        bring,
      ];
    },
    build: () => {
      const left = new Set(data.rows ? data.rows.columns : []);
      const on = [...$('sf-keys').children]
        .map((row) => ({ left: row.children[0].value, right: row.children[2].value }))
        .filter((k) => k.left && k.right);
      const keyRight = new Set(on.map((k) => k.right));
      let picked = $('sf-bring-cols') ? chosenCols('sf-bring-cols') : [];
      if (!picked.length) picked = (data.joinColumns || []).filter((c) => !keyRight.has(c));
      const columns = picked.map((c) => ({ column: c, as: left.has(c) ? `${c}_2` : c }));
      return { op: 'join', right: { pipeline: $('sf-right').value }, how: $('sf-how').value, on, columns };
    },
  },
  related: {
    label: 'Columns from a linked table',
    fields: (s) => {
      if (isFarRelated(s)) {
        return [h('p', { class: 'muted' }, 'This step goes through several links or sums up rows first. Change it in the pivot table builder, or as text in the Steps Editor.')];
      }
      const here = data.rows ? data.rows.columns : [];
      const links = usableLinks(data.view, data.pipeline, here);
      const chosen = s ? links.find((l) => l.link === s.relationship && Boolean(l.reverse) === Boolean(s.reverse)) : links[0];
      const linkSel = h(
        'select',
        { id: 'sf-link', 'aria-label': 'Linked table' },
        links.map((l, i) => option(String(i), `${inputName({ pipeline: l.other })} (${l.here} = ${l.otherColumn})`, l === chosen)),
      );
      const cols = h('div', { id: 'sf-rel' });
      const load = async () => {
        const l = links[Number(linkSel.value)];
        data.joinColumns = l ? (await columnsOf(l.other)).filter((c) => c.toLowerCase() !== l.otherColumn.toLowerCase()) : [];
        const picked = s && l === chosen ? s.columns.map((c) => c.column) : [];
        fill(cols, caption('Columns to bring in (leave none ticked for all)'), columnSelect('sf-rel-cols', true, picked, data.joinColumns, 'Columns to bring in'));
      };
      linkSel.addEventListener('change', load);
      load();
      return [caption('Linked table (Combine > Relationships)'), linkSel, cols];
    },
    build: (s) => {
      if (isFarRelated(s)) return s;
      const here = data.rows ? data.rows.columns : [];
      const l = usableLinks(data.view, data.pipeline, here)[Number($('sf-link').value)];
      let picked = $('sf-rel-cols') ? chosenCols('sf-rel-cols') : [];
      if (!picked.length) picked = data.joinColumns || [];
      // Names this step already gave stay as they were.
      const old = s && s.relationship === l.link ? new Map(s.columns.map((c) => [c.column, c.as])) : new Map();
      const taken = new Set(here.filter((c) => ![...old.values()].includes(c)).map((c) => c.toLowerCase()));
      const fresh = relatedNames(inputName({ pipeline: l.other }), picked.filter((c) => !old.has(c)), taken);
      let k = 0;
      const columns = picked.map((c) => ({ column: c, as: old.has(c) ? old.get(c) : fresh[k++] }));
      const step = { op: 'related', relationship: l.link, columns };
      if (l.reverse) step.reverse = true;
      return step;
    },
  },
  append: {
    label: 'Append another source',
    fields: (s) => [caption('Rows from (columns match by name)'), pipelineSelect('sf-right', s ? s.right.pipeline || s.right.source : '')],
    build: () => ({ op: 'append', right: { pipeline: $('sf-right').value } }),
  },
  pivot: {
    label: 'Pivot (values to columns)',
    wide: true,
    fields: (s, at) => {
      const list = h('div', { id: 'sf-values', class: 'value-list' });
      const showValues = (values, ticked, more) => {
        fill(
          list,
          values.map((v) =>
            h('label', { class: 'check-row' }, h('input', { type: 'checkbox', checked: ticked(v), dataset: { value: JSON.stringify(v) } }), ' ', valueText(v)),
          ),
          more ? h('div', { class: 'muted' }, 'Only the first 50 values are listed.') : null,
        );
      };
      if (s) showValues(s.values.map((v) => v.value), () => true, false);
      const find = async () => {
        const r = await call('data_distinct', { pipeline: data.pipeline, column: $('sf-pcol').value, upto: at });
        if (r.kind !== 'values') {
          toast(r.message || 'Could not list the values.', 'error');
          return;
        }
        const had = new Set([...list.querySelectorAll('input:checked')].map((i) => i.dataset.value));
        showValues(r.values, (v) => !had.size || had.has(JSON.stringify(v)), r.more);
      };
      return [
        caption('Row labels'),
        columnSelect('sf-cols', true, s ? s.rows : []),
        caption('Column whose values become columns'),
        columnSelect('sf-pcol', false, s ? s.pivot_column : ''),
        h('button', { id: 'sf-find', class: 'btn-subtle btn-xs', type: 'button', onclick: find }, 'Find values'),
        list,
        caption('Fill each cell with'),
        choice('sf-op', Object.fromEntries([...AGGREGATES.filter((f) => f !== 'count_distinct'), ...(s && s.function === 'formula' ? ['formula'] : [])].map((f) => [f, f.replaceAll('_', ' ')])), s ? s.function : 'sum', 'Summary'),
        columnSelect('sf-col', false, s ? s.column || '' : ''),
      ];
    },
    build: (old) => {
      const values = [...$('sf-values').querySelectorAll('input:checked')].map((i) => {
        const v = JSON.parse(i.dataset.value);
        return { value: v, as: valueText(v) };
      });
      const fn = $('sf-op').value;
      const step = { op: 'pivot', rows: chosenCols('sf-cols'), pivot_column: $('sf-pcol').value, values, function: fn };
      if (fn === 'formula') step.column = old.column;
      else if (fn !== 'count') step.column = $('sf-col').value;
      if (old && old.calculated) step.calculated = old.calculated;
      // Further summaries from the pivot table builder stay while the
      // values do; with other values their column names no longer fit.
      if (old && old.measures && old.measures.length) {
        const same = old.values.length === values.length && old.values.every((v, i) => JSON.stringify(v.value) === JSON.stringify(values[i].value));
        if (same) {
          step.values = old.values;
          step.measures = old.measures;
        } else toast('The other summaries were dropped because the values changed. Build it again with Pivot table to keep several.');
      }
      // So do the totals; a Total column for each summary that is left.
      if (old && old.totals && step.rows.length) {
        step.totals = old.totals;
        if (old.subtotals_on_top) step.subtotals_on_top = true;
      }
      keepArrange(step, old, step.rows || []);
      if (old && old.total_names && old.total_names.length) step.total_names = old.total_names.slice(0, 1 + (step.measures || []).length);
      return step;
    },
  },
  unpivot: {
    label: 'Unpivot (columns to rows)',
    fields: (s) => [
      caption('Columns to turn into rows'),
      columnSelect('sf-cols', true, s ? s.columns : []),
      textBox('sf-name', 'Name column', s ? s.name : 'Attribute'),
      textBox('sf-value', 'Value column', s ? s.value : 'Value'),
    ],
    build: () => ({ op: 'unpivot', columns: chosenCols('sf-cols'), name: $('sf-name').value.trim(), value: $('sf-value').value.trim() }),
  },
};

/** Opens a step form; with `index`, it edits that step in place. */
async function openStepForm(kind, index) {
  const form = STEP_FORMS[kind];
  const p = currentPipeline();
  if (!form || !p) return;
  if ((kind === 'join' || kind === 'append') && !otherPipelines().length) {
    toast('Add another source first, then merge or append it here.');
    return;
  }
  if (kind === 'related' && !usableLinks(data.view, p.id, data.rows ? data.rows.columns : []).length) {
    toast('This table has no link yet. Link it to another table with Combine > Relationships first.');
    return;
  }
  const editing = Number.isInteger(index) ? p.steps[index] : null;
  // The form lists the columns as they are just before the step.
  const at = editing ? index : p.steps.length;
  const want = at >= p.steps.length ? null : at;
  if (data.upto !== want) {
    data.upto = want;
    renderSteps();
    await loadPreview();
  }
  $('step-form-title').textContent = editing ? `Edit: ${form.label}` : form.label;
  fill($('step-form-fields'), form.fields(editing, want ?? undefined));
  $('step-form').classList.toggle('wide', Boolean(form.wide));
  $('step-form-add').textContent = editing ? 'Save step' : 'Add step';
  show($('step-form'), true);
  $('step-form-add').onclick = async () => {
    const step = form.build(editing);
    const steps = p.steps.slice();
    if (editing) steps[index] = step;
    else steps.push(step);
    if (await setSteps(steps, p.off || [])) show($('step-form'), false);
  };
}

// ---------------------------------------------------------------- dialogs

/** The Data panel's own dialog. Returns a close function. */
function dataDialog(title, body, actions = [], onCancel = null) {
  const modal = $('modal-data');
  // In a pop-out editor window the editor is the whole page: it closes with
  // the window.
  const close = page
    ? undefined
    : () => {
        show(modal, false);
        modal.onkeydown = null;
      };
  $('modal-data-card').classList.remove('wide');
  fill(
    $('modal-data-card'),
    h('div', { class: 'modal-header' }, h('strong', { id: 'modal-data-title' }, title)),
    h('div', { class: 'modal-body' }, body),
    h(
      'div',
      { class: 'modal-footer' },
      page ? null : h('button', { class: 'btn-subtle', type: 'button', onclick: () => cancel() }, actions.length ? 'Cancel' : 'Close'),
      actions.map(([label, run]) => h('button', { class: 'btn-primary', type: 'button', onclick: () => run(close) }, label)),
    ),
  );
  // Cancel (or Escape) also runs `onCancel`; an action's own close does not.
  const cancel = () => {
    close();
    if (onCancel) onCancel();
  };
  modal.onkeydown = page
    ? null
    : (e) => {
        if (e.key === 'Escape') cancel();
      };
  show(modal, true);
  return close;
}

/**
 * The "Pop out" button of the SQL Editor and the Steps Editor: opens the
 * editor in a window of its own (on a second monitor when there is one) and
 * closes the dialog here. `ready()` says whether it may go now.
 */
function popOutButton(editor, args, ready = () => true) {
  const btn = h(
    'button',
    { id: `dd-${editor}-popout`, class: 'btn-subtle btn-xs', type: 'button', title: 'Open this editor in a window of its own, maximised on your other monitor if you have one' },
    '⧉ Pop out',
  );
  let close = null;
  btn.onclick = async () => {
    if (!ready()) return;
    const r = await call('open_editor_window', { editor, ...args });
    if (r.kind === 'error') {
      toast(r.message || 'The editor could not open in its own window.', 'error');
      return;
    }
    if (close) close();
  };
  return { btn: page ? null : btn, closeWith: (fn) => (close = fn) };
}

function findButton(editor) {
  return h('button', { id: 'dd-find-open', class: 'btn-subtle btn-xs', type: 'button', title: 'Find and replace in the text (Ctrl+F)', onclick: () => editor.openFind() }, 'Find');
}

async function useCalcTable() {
  const ov = await call('calc_overview');
  const tables = ov.kind === 'calc_overview' ? ov.tables : [];
  if (!tables.length) {
    toast('Make a table in Calc first.');
    return;
  }
  const pick = h('select', { id: 'dd-calc-table', 'aria-label': 'Calc table' }, tables.map((t) => option(t.name, `${t.name} (${t.rows} rows)`)));
  dataDialog(
    'Use a Calc table',
    [h('p', null, 'The table’s rows become a source here. Edits in Calc show up here, and Calc tables filled from this source update with Refresh all.'), pick],
    [
      [
        'Use table',
        async (close) => {
          const r = await callInOrder('data_add_calc_source', { table: pick.value });
          if (r.kind === 'error') {
            toast(r.message, 'error');
            return;
          }
          close();
          data.view = r;
          data.pipeline = r.pipelines.length ? r.pipelines[r.pipelines.length - 1].id : null;
          data.offset = 0;
          data.upto = null;
          renderSources();
          renderSteps();
          loadPreview();
        },
      ],
    ],
  );
}

async function summarise() {
  const p = currentPipeline();
  if (!p) return;
  const r = await call('data_summary', { pipeline: p.id, upto: data.upto });
  if (r.kind !== 'summary') {
    toast(r.message || 'Could not summarise these rows.', 'error');
    return;
  }
  const n = (x) => x.toLocaleString();
  dataDialog(
    `Summarise columns · ${n(r.rows)} rows`,
    h(
      'div',
      { class: 'summary-scroll' },
      h(
        'table',
        { class: 'excel-grid', id: 'dd-summary' },
        h('thead', null, h('tr', null, ['Column', 'Type', 'Filled', 'Empty', 'Different values', 'Lowest', 'Highest'].map((t) => h('th', null, t)))),
        h(
          'tbody',
          null,
          r.columns.map((c) =>
            h(
              'tr',
              null,
              h('td', null, c.name),
              h('td', { class: 'muted' }, c.type),
              h('td', { class: 'num' }, n(c.filled)),
              h('td', { class: 'num' }, n(c.empty)),
              h('td', { class: 'num' }, n(c.distinct)),
              h('td', null, c.lowest ?? ''),
              h('td', null, c.highest ?? ''),
            ),
          ),
        ),
      ),
    ),
  );
}

/** The name a step list goes by: a view's own name, or its source's. */
function pipelineLabel(p) {
  if (p.name) return p.name;
  const s = sourceOf(p);
  return s ? s.display_name : p.input;
}

/** Number formats of a value field, by the names that `add_pivot` takes. */
const PIVOT_FORMATS = { '': 'Format: not set', general: 'General', thousands: '1,234', number: '1,234.56', percent: '12.34%', taka: '৳1,234.56', accounting: '(1,234.56)' };
/** The summaries of a linked table whose rows are summed up first. */
const SUMMED_LABELS = { sum: 'Sum', count: 'Count', min: 'Min', max: 'Max' };
const SUMMARY_LABELS = { sum: 'Sum', average: 'Average', count: 'Count', count_distinct: 'Distinct count', min: 'Min', max: 'Max', median: 'Median', standard_deviation: 'Standard deviation', variance: 'Variance', product: 'Product', first: 'First', last: 'Last' };
// Each area has a letter and a colour: the field list's buttons and the
// area boxes share them, so a field name keeps the room.
const AREAS = [
  ['filters', 'Filters', 'F'],
  ['rows', 'Rows', 'R'],
  ['cols', 'Columns', 'C'],
  ['values', 'Values', 'V'],
];

function areaButton(key, title, letter, field, run) {
  const b = stepButton(letter, `Add ${field} to ${title}`, run);
  b.className = `pb-area-btn pb-area-${key}`;
  return b;
}

const areaBadge = (key, letter) => h('span', { class: `pb-area-badge pb-area-${key}`, 'aria-hidden': 'true' }, letter);

/** How a value field's numbers are shown ("Show values as"), by the kind a layout saves. */
const SHOW_AS = {
  '': 'Show: as they are',
  share_of_grand_total: 'Share of grand total',
  share_of_row_total: 'Share of row total',
  share_of_column_total: 'Share of column total',
  share_of_parent_total: 'Share of parent total',
  difference_from: 'Difference from…',
  percent_difference_from: '% difference from…',
  rank: 'Rank, largest first',
  rank_smallest: 'Rank, smallest first',
  running_total: 'Running total in…',
};
/** How values are shown, in the words that `add_pivot` reads after "as". */
function showWords(show) {
  if (!show) return '';
  const { kind, field, item, smallest_first: smallest } = show;
  if (kind === 'difference_from') return `difference from ${field} = ${item}`;
  if (kind === 'percent_difference_from') return `% difference from ${field} = ${item}`;
  if (kind === 'running_total') return `running total in ${field}`;
  if (kind === 'rank') return smallest ? 'rank smallest first' : 'rank';
  return kind.replaceAll('_', ' ');
}
/** "Sum of Amount", "Count", "Sum of Amount as rank": also how `add_pivot` reads them. */
const summaryLabel = (v) => {
  // A calculated field goes by its own name.
  const base = v.fn === 'formula' ? v.column : v.fn === 'count' && !v.column ? 'Count' : `${SUMMARY_LABELS[v.fn]} of ${v.column}`;
  return v.show ? `${base} as ${showWords(v.show)}` : base;
};

/** How the dates or numbers of a field are put together, as `add_pivot` reads it after "by". */
const DATE_PARTS = { year: 'Year', quarter: 'Quarter', month: 'Month', 'month name': 'Month, all years', week: 'Week', day: 'Day' };
/** The tests of a condition, as `add_pivot` reads them; those of a value come after "where". */
const LABEL_TESTS = {
  contains: 'contains',
  'does not contain': 'does not contain',
  'begins with': 'begins with',
  'ends with': 'ends with',
  '=': 'is',
  '<>': 'is not',
  '>': 'is more than',
  '>=': 'is at least',
  '<': 'is less than',
  '<=': 'is at most',
  between: 'is between',
};
const VALUE_TESTS = Object.fromEntries(['>', '>=', '<', '<=', '=', '<>', 'between'].map((k) => [k, LABEL_TESTS[k]]));

/** Whether a Related columns step is one that its form can't show. */
const isFarRelated = (s) => Boolean(s && ((s.then || []).length || s.columns.some((c) => c.summary)));

/** The column that a field of the pivot table is made from: "Date" for "Date by month". */
function baseField(fields, name) {
  if (fields.some((f) => f.name === name)) return name;
  const fits = fields.filter((f) => name.startsWith(`${f.name} by `));
  return fits.sort((a, b) => b.name.length - a.name.length)[0]?.name || null;
}

/** A list of how to group a field in Rows or Columns; nothing for plain text. */
function groupSelect(item, field, picked) {
  const dates = /DATE|TIMESTAMP/i.test(field.kind);
  if (!dates && !field.number) return [];
  const by = item.column === field.name ? '' : item.column.slice(field.name.length + 4);
  const size = h('input', {
    type: 'text',
    class: 'pb-group-size',
    value: dates ? '' : by,
    maxlength: 200,
    placeholder: '1000, or 0, 1000, 5000',
    'aria-label': `Ranges of ${field.name}`,
    title: 'The size of each range, such as 1000 or 1 lakh; or the numbers between the ranges, such as 0, 1000, 5000',
    onchange: (e) => picked(e.target.value.trim()),
  });
  const ways = dates ? { '': 'Each date', ...DATE_PARTS } : { '': 'Each number', ranges: 'In ranges of…' };
  const pick = h(
    'select',
    {
      class: 'pb-group-by',
      'aria-label': `Group ${field.name}`,
      onchange: (e) => {
        if (e.target.value !== 'ranges') picked(e.target.value);
        else {
          show(size, true);
          size.focus();
        }
      },
    },
    Object.entries(ways).map(([v, l]) => option(v, l, v === (dates || !by ? by : 'ranges'))),
  );
  show(size, !dates && Boolean(by));
  return dates ? [pick] : [pick, size];
}

/**
 * Pivot table builder, like Excel's field list: pick a source, then put its
 * fields in Filters, Rows, Columns and Values (several in each). The core's
 * `add_pivot` makes a new named view on that source of it, so the source
 * itself stays as it is; this only gathers what is in the areas.
 */
/** The view `id` and every view built on it (a pivot cannot read itself). */
function viewAndDependents(id) {
  const out = new Set([id]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const p of data.view.pipelines) {
      if (!out.has(p.id) && out.has(p.input)) {
        out.add(p.id);
        grew = true;
      }
    }
  }
  return out;
}

/** The number format of a value field: a preset, or a code of one's own. */
function formatSelect(item, label) {
  const own = Boolean(item.format) && !(item.format in PIVOT_FORMATS);
  const code = h('input', {
    type: 'text',
    class: 'pb-format-code',
    value: own ? item.format.trim() : '',
    maxlength: 100,
    placeholder: '#,##0.0',
    'aria-label': `Format code for ${label}`,
    title: 'A number format code as in Excel, such as #,##0.0 or 0.0%',
    oninput: (e) => (item.format = e.target.value || ' '),
  });
  const pick = h(
    'select',
    {
      class: 'pb-format',
      'aria-label': `Number format for ${label}`,
      title: 'How the numbers look in the Calc table and the report. The Data panel shows them as they are.',
      onchange: (e) => {
        const typed = e.target.value === 'own';
        item.format = typed ? code.value || ' ' : e.target.value;
        show(code, typed);
        if (typed) code.focus();
      },
    },
    Object.entries(PIVOT_FORMATS).map(([v, l]) => option(v, l, v === (item.format || ''))),
    option('own', 'Own code…', own),
  );
  show(code, own);
  return [pick, code];
}

/**
 * How a value field's numbers are shown: as they are, a share, a difference
 * from an item of a Rows or Columns field, a rank, or a running total along
 * such a field. `fields` are those in
 * Rows and Columns; `items(field)` lists a field's values for the item box.
 */
function showSelect(item, label, fields, items, redraw) {
  const s = item.show;
  const chosen = !s ? '' : s.kind === 'rank' && s.smallest_first ? 'rank_smallest' : s.kind;
  const compare = chosen.endsWith('difference_from');
  const along = chosen === 'running_total';
  const fieldPick = h(
    'select',
    {
      class: 'pb-show-field',
      'aria-label': along ? `Field that ${label} adds up along` : `Field to compare ${label} in`,
      onchange: (e) => {
        item.show = { ...item.show, field: e.target.value, ...(along ? {} : { item: '' }) };
        redraw();
      },
    },
    fields.map((f) => option(f, f, s && f === s.field)),
  );
  const list = h('datalist', { id: `pb-items-${Math.random().toString(36).slice(2)}` });
  const itemBox = h('input', {
    type: 'text',
    class: 'pb-show-item',
    value: (s && s.item) || '',
    list: list.id,
    maxlength: 200,
    placeholder: 'Item, such as Jan',
    'aria-label': `Item to compare ${label} with`,
    oninput: (e) => (item.show = { ...item.show, item: e.target.value }),
  });
  if (compare && s.field) items(s.field).then((names) => fill(list, names.map((n) => h('option', { value: n }))));
  const pick = h(
    'select',
    {
      class: 'pb-show',
      'aria-label': `Show ${label} as`,
      title: 'Show values as: shares and differences are worked out by the app from the rows, in the same query.',
      onchange: (e) => {
        const v = e.target.value;
        if (!v) delete item.show;
        else if (v === 'rank_smallest') item.show = { kind: 'rank', smallest_first: true };
        else if (v.endsWith('difference_from')) item.show = { kind: v, field: (s && s.field) || fields[0] || '', item: (s && s.item) || '' };
        // The field nearest the numbers, as most running totals go along it.
        else if (v === 'running_total') item.show = { kind: v, field: (s && s.field) || fields.at(-1) || '' };
        else item.show = { kind: v };
        redraw();
      },
    },
    Object.entries(SHOW_AS).map(([v, l]) => option(v, l, v === chosen)),
  );
  if (along) return [pick, fieldPick];
  return compare ? [pick, fieldPick, itemBox, list] : [pick];
}

/** The pipeline whose pivot the Edit pivot button opens, if any. */
function editablePivot() {
  const p = currentPipeline();
  return p && p.pivot ? p : null;
}

/**
 * The pivot table builder. With `edit` (a view's ID) it opens that view's
 * saved layout and saves the changes back to the same view, so tables and
 * charts that read it follow.
 */
async function pivotBuilder(edit = null) {
  if (!data.view || !data.view.pipelines.length) {
    toast('Add a source first, then build a pivot table from it.');
    return;
  }
  const editing = edit ? data.view.pipelines.find((p) => p.id === edit && p.pivot) : null;
  if (edit && !editing) {
    toast('This view was not made with the pivot table builder, so its steps are edited in Applied Steps.', 'error');
    return;
  }
  const blocked = editing ? viewAndDependents(editing.id) : new Set();
  const choices = data.view.pipelines.filter((p) => !blocked.has(p.id));
  if (!choices.length) {
    toast('There is no other source for this pivot to read.', 'error');
    return;
  }
  const start = editing ? editing.input : data.pipeline || choices[0].id;
  const pb = { source: choices.some((p) => p.id === start) ? start : choices[0].id, fields: [], filters: [], rows: [], cols: [], values: [], sort: [], conditions: [], calculated: [] };
  // The saved layout, applied once the source's fields are known.
  let layout = editing ? editing.pivot : null;
  const sourceSel = h(
    'select',
    { id: 'pb-source', 'aria-label': 'Source' },
    choices.map((p) => option(p.id, pipelineLabel(p), p.id === pb.source)),
  );
  const nameBox = textBox('pb-name', 'Pivot table name');
  if (editing) nameBox.value = editing.name || '';
  const fieldList = h('div', { id: 'pb-fields', class: 'pb-fields' });
  const boxes = Object.fromEntries(AREAS.map(([key]) => [key, h('div', { id: `pb-${key}`, class: 'pb-chips' })]));
  const totals = choice('pb-totals', TOTALS, 'grand', 'Total rows');
  const tick = (id, checked, text) => h('label', { class: 'check-row' }, h('input', { type: 'checkbox', id, checked }), ' ', text);
  const onTop = tick('pb-subtotals-top', false, 'Subtotals above their group');
  const totalColumn = tick('pb-total-column', true, 'Total column');
  const form = choice('pb-form', FORMS, 'tabular', 'Layout in the report');
  const repeat = tick('pb-repeat-labels', true, 'Repeat labels in every row');
  const blankLines = tick('pb-blank-lines', false, 'Blank line after each group');
  const isTicked = (label) => label.querySelector('input').checked;
  totals.addEventListener('change', () => draw());
  form.addEventListener('change', () => {
    // As in Excel: only the tabular form starts with every label.
    repeat.querySelector('input').checked = form.value === 'tabular';
    draw();
  });
  // The values in a field, ticked where `keep` has them (all without it).
  const listValues = async (item, keep = null) => {
    const r = await call('pivot_fields', { from: pb.source, values_of: item.column, ...(editing ? { pivot: editing.id } : {}) });
    if (r.kind !== 'pivot_fields') return r.message || 'Could not list the values.';
    const kept = keep && new Set(keep.map((v) => JSON.stringify(v)));
    item.values = r.values;
    item.more = !!r.more;
    item.ticked = new Set(r.values.map((v) => JSON.stringify(v)).filter((k) => !kept || kept.has(k)));
    return null;
  };

  // The values of a field, as text, for the item a difference compares with.
  const itemCache = new Map();
  const itemsOf = async (column) => {
    if (!itemCache.has(column)) {
      const r = await call('pivot_fields', { from: pb.source, values_of: column, ...(editing ? { pivot: editing.id } : {}) });
      itemCache.set(column, r.kind === 'pivot_fields' ? r.values.map(valueText) : []);
    }
    return itemCache.get(column);
  };
  const inArea = (key, column) => pb[key].some((x) => x.column === column);
  const add = async (key, column) => {
    if (key !== 'values' && inArea(key, column)) return;
    // A field is a row or a column, not both.
    if (key === 'rows') pb.cols = pb.cols.filter((x) => x.column !== column);
    if (key === 'cols') pb.rows = pb.rows.filter((x) => x.column !== column);
    if (key === 'values') {
      const field = pb.fields.find((f) => f.name === column);
      pb.values.push({ column, fn: !field ? 'formula' : field.number ? 'sum' : 'count' });
    } else if (key === 'filters') {
      const f = { column, values: null, ticked: new Set(), more: false };
      pb.filters.push(f);
      draw();
      const failed = await listValues(f);
      if (failed) {
        toast(failed, 'error');
        return;
      }
    } else {
      pb[key].push({ column });
    }
    draw();
  };
  const move = (key, i, d) => {
    const list = pb[key];
    const k = i + d;
    if (k < 0 || k >= list.length) return;
    [list[i], list[k]] = [list[k], list[i]];
    draw();
  };
  /** Whether a condition keeps the labels of a field in Rows by a value. */
  const isByValue = (text, field) => text.startsWith(`${field} `) && /^(top|bottom|where) /.test(text.slice(field.length + 1));
  const remove = (key, i) => {
    const [gone] = pb[key].splice(i, 1);
    if (key === 'rows') pb.conditions = pb.conditions.filter((t) => !isByValue(t, gone.column));
    draw();
  };

  // Calculated fields: each as a line of text ("Profit = Sales - Cost") that can be changed or removed, and a small form for another.
  const calculatedList = h('div', { id: 'pb-calculated', class: 'pb-chips' });
  const calculatedName = (text) => text.split('=')[0].trim();
  const calculatedNames = () => pb.calculated.map(calculatedName);
  const formula = { name: '', text: '' };
  function drawCalculated() {
    const same = (a, b) => a.toLowerCase() === b.toLowerCase();
    const box = (key, label, placeholder, max) =>
      h('input', { type: 'text', class: `pb-calc-${key}`, value: formula[key], maxlength: max, placeholder, 'aria-label': label, oninput: (e) => (formula[key] = e.target.value) });
    const nameInput = box('name', 'Name of the calculated field', 'Profit', 128);
    const formulaInput = box('text', 'Formula of the calculated field', 'Sales - Cost', 900);
    const numbers = [...pb.fields.filter((f) => f.number).map((f) => f.name), ...calculatedNames()];
    const insert = h(
      'select',
      {
        class: 'pb-calc-field',
        'aria-label': 'Put a field in the formula',
        onchange: (e) => {
          const at = formulaInput.selectionStart ?? formulaInput.value.length;
          const name = /^\w+$/.test(e.target.value) ? e.target.value : `[${e.target.value}]`;
          formulaInput.value = formula.text = formulaInput.value.slice(0, at) + name + formulaInput.value.slice(formulaInput.selectionEnd ?? at);
          e.target.value = '';
          formulaInput.focus();
          formulaInput.setSelectionRange(at + name.length, at + name.length);
        },
      },
      option('', 'Put in a field…', true),
      numbers.map((n) => option(n, n)),
    );
    const addIt = () => {
      const name = formula.name.trim();
      const text = formula.text.trim().replace(/^=\s*/, '');
      if (!name || !text) {
        toast('Give the calculated field a name and a formula, such as Profit and Sales - Cost.', 'error');
        return;
      }
      if (name.includes('=') || pb.fields.some((f) => same(f.name, name))) {
        toast(name.includes('=') ? 'The name can’t have = in it.' : `${name} is a field of the source already. Give another name.`, 'error');
        return;
      }
      const at = pb.calculated.findIndex((t) => same(calculatedName(t), name));
      if (at >= 0) pb.calculated[at] = `${calculatedName(pb.calculated[at])} = ${text}`;
      else {
        pb.calculated.push(`${name} = ${text}`);
        // As in Excel: a new one is shown at once.
        pb.values.push({ column: name, fn: 'formula' });
      }
      Object.assign(formula, { name: '', text: '' });
      draw();
    };
    fill(calculatedList, [
      ...pb.calculated.map((text, i) => {
        const name = calculatedName(text);
        return h(
          'div',
          { class: 'pb-chip pb-condition' },
          h(
            'div',
            { class: 'pb-chip-head' },
            h('span', { class: 'pb-chip-name', title: text }, text),
            stepButton('✎', `Change the formula of ${name}`, () => {
              Object.assign(formula, { name, text: text.slice(text.indexOf('=') + 1).trim() });
              drawCalculated();
              calculatedList.querySelector('.pb-calc-text').focus();
            }),
            stepButton('✕', `Remove the calculated field ${name}`, () => {
              pb.calculated.splice(i, 1);
              pb.values = pb.values.filter((v) => v.fn !== 'formula' || v.column !== name);
              draw();
            }),
          ),
        );
      }),
      h('div', { class: 'pb-chip-head pb-new-condition pb-new-calculated' }, nameInput, ' = ', formulaInput, insert, stepButton('Add', 'Add or change this calculated field', addIt)),
    ]);
  }

  // The values as rows are put in order and kept by: without how they are shown.
  const plainValues = () => [...new Set((pb.values.length ? pb.values : [{ fn: 'count', column: null }]).map((v) => summaryLabel({ ...v, show: null })))];
  const fieldNames = () => [...pb.rows, ...pb.cols].map((x) => x.column);
  /** The field that an order is for, the longest that fits. */
  const sortField = (text) =>
    fieldNames()
      .filter((f) => text.startsWith(`${f} `))
      .sort((a, b) => b.length - a.length)[0];

  /** A list of orders for a field in Rows or Columns; only rows go by a value. */
  function sortSelect(key, item) {
    const f = item.column;
    const now = pb.sort.find((t) => sortField(t) === f) || '';
    const ways = { '': 'In order: first to last', [`${f} descending`]: 'In order: last to first' };
    if (key === 'rows') {
      for (const v of plainValues()) {
        ways[`${f} by ${v}`] = `${v}, largest first`;
        ways[`${f} by ${v}, smallest first`] = `${v}, smallest first`;
      }
    }
    return h(
      'select',
      {
        class: 'pb-sort',
        'aria-label': `Order of ${f}`,
        title: 'The order of its labels. Names of months go by the calendar. Each subtotal stays with its group.',
        onchange: (e) => {
          pb.sort = pb.sort.filter((t) => sortField(t) !== f);
          if (e.target.value) pb.sort.push(e.target.value);
        },
      },
      Object.entries(ways).map(([v, l]) => option(v, l, v === now)),
    );
  }

  // Conditions: each as a line of text with a ✕, and a small form for another.
  const conditionList = h('div', { id: 'pb-conditions', class: 'pb-chips' });
  const draft = { field: '', kind: 'top', by: '', test: '>', label: 'contains', a: '', b: '' };
  function drawConditions() {
    const rows = pb.rows.map((x) => x.column);
    const all = [...new Set([...rows, ...pb.cols.map((x) => x.column), ...pb.fields.map((f) => f.name)])];
    if (!all.includes(draft.field)) draft.field = all[0] || '';
    const ranked = rows.includes(draft.field);
    // Only a field in Rows has a top or values of its own. The choice itself stays, for when one is there.
    const kind = ranked ? draft.kind : 'label';
    const values = plainValues();
    if (!values.includes(draft.by)) draft.by = values[0];
    const pick = (key, entries, label, now = draft[key]) =>
      h(
        'select',
        {
          class: `pb-cond-${key}`,
          'aria-label': label,
          onchange: (e) => {
            draft[key] = e.target.value;
            drawConditions();
          },
        },
        entries.map(([v, l]) => option(v, l, v === now)),
      );
    const box = (key, label) =>
      h('input', { type: 'text', class: `pb-cond-${key}`, value: draft[key], maxlength: 200, 'aria-label': label, oninput: (e) => (draft[key] = e.target.value) });
    const kinds = [...(ranked ? [['top', 'top'], ['bottom', 'bottom'], ['value', 'where a value…']] : []), ['label', 'by its label…']];
    const parts = [pick('field', all.map((c) => [c, c]), 'Field of the condition'), pick('kind', kinds, 'Kind of condition', kind)];
    const byValue = () => pick('by', values.map((v) => [v, v]), 'Value of the condition');
    if (kind === 'label') parts.push(pick('label', Object.entries(LABEL_TESTS), 'Test'), box('a', 'Text, number or date'));
    else if (kind === 'value') parts.push(byValue(), pick('test', Object.entries(VALUE_TESTS), 'Test'), box('a', 'Number'));
    else parts.push(box('a', 'How many'), ' by ', byValue());
    if ((kind === 'label' ? draft.label : kind === 'value' ? draft.test : '') === 'between') parts.push(' and ', box('b', 'The largest'));
    const addIt = () => {
      const [a, b] = [draft.a.trim(), draft.b.trim()];
      const test = kind === 'label' ? draft.label : draft.test;
      if (!a || (test === 'between' && kind !== 'top' && kind !== 'bottom' && !b)) {
        toast('Fill in the condition first.', 'error');
        return;
      }
      const ends = test === 'between' ? `between ${a} and ${b}` : `${test} ${a}`;
      const text =
        kind === 'label' ? `${draft.field} ${ends}` : kind === 'value' ? `${draft.field} where ${draft.by} ${ends}` : `${draft.field} ${kind} ${a} by ${draft.by}`;
      if (!pb.conditions.includes(text)) pb.conditions.push(text);
      Object.assign(draft, { a: '', b: '' });
      drawConditions();
    };
    fill(conditionList, [
      ...pb.conditions.map((text, i) =>
        h(
          'div',
          { class: 'pb-chip pb-condition' },
          h(
            'div',
            { class: 'pb-chip-head' },
            h('span', { class: 'pb-chip-name', title: text }, text),
            stepButton('✕', `Remove the condition ${text}`, () => {
              pb.conditions.splice(i, 1);
              drawConditions();
            }),
          ),
        ),
      ),
      h('div', { class: 'pb-chip-head pb-new-condition' }, parts, stepButton('Add', 'Add this condition', addIt)),
    ]);
  }

  function chip(key, title, item, i) {
    const n = pb[key].length;
    const label = key === 'values' ? summaryLabel(item) : item.column;
    const parts = [h('span', { class: 'pb-chip-name' }, label)];
    if (key === 'values') {
      parts.push(
        // A calculated field is worked out from sums: it has no other summary.
        item.fn === 'formula'
          ? null
          : h(
              'select',
              {
                'aria-label': `Summary for ${item.column}`,
                onchange: (e) => {
                  item.fn = e.target.value;
                  draw();
                },
              },
              Object.entries(pb.fields.find((f) => f.name === item.column)?.summed ? SUMMED_LABELS : SUMMARY_LABELS).map(([v, l]) => option(v, l, v === item.fn)),
            ),
        formatSelect(item, label),
        showSelect(item, label, [...pb.rows, ...pb.cols].map((x) => x.column), itemsOf, draw),
      );
    }
    if (key === 'rows' || key === 'cols') {
      const field = pb.fields.find((f) => f.name === baseField(pb.fields, item.column));
      const regroup = (by) => {
        const name = by ? `${field.name} by ${by}` : field.name;
        if (name !== item.column && (inArea('rows', name) || inArea('cols', name))) toast(`${name} is there already.`, 'error');
        else {
          // What named it follows.
          const old = item.column;
          const renamed = (t) => `${name}${t.slice(old.length)}`;
          pb.sort = pb.sort.map((t) => (sortField(t) === old ? renamed(t) : t));
          pb.conditions = pb.conditions.map((t) => (isByValue(t, old) ? renamed(t) : t));
          for (const v of pb.values) if (v.show && v.show.field === old) v.show = { ...v.show, field: name };
          item.column = name;
        }
        draw();
      };
      if (field) parts.push(...groupSelect(item, field, regroup));
      parts.push(sortSelect(key, item));
    }
    parts.push(
      h(
        'span',
        { class: 'pb-chip-actions' },
        stepButton('↑', `Move ${item.column} up in ${title}`, () => move(key, i, -1), i === 0),
        stepButton('↓', `Move ${item.column} down in ${title}`, () => move(key, i, 1), i === n - 1),
        stepButton('✕', `Remove ${item.column} from ${title}`, () => remove(key, i)),
      ),
    );
    const row = h('div', { class: 'pb-chip' }, h('div', { class: 'pb-chip-head' }, parts));
    if (key === 'filters') {
      if (!item.values) row.append(h('div', { class: 'muted' }, 'Listing values…'));
      else {
        const pick = settingSelect(null, item.setting || '', 'the values ticked', (name) => {
          item.setting = name;
          draw();
        });
        if (pick) row.append(pick);
      }
      if (item.values && !item.setting) {
        row.append(
          h(
            'div',
            { class: 'value-list' },
            item.values.map((v) => {
              const k = JSON.stringify(v);
              return h(
                'label',
                { class: 'check-row' },
                h('input', {
                  type: 'checkbox',
                  checked: item.ticked.has(k),
                  'aria-label': `Keep ${valueText(v)}`,
                  onchange: (e) => (e.target.checked ? item.ticked.add(k) : item.ticked.delete(k)),
                }),
                ' ',
                valueText(v),
              );
            }),
            item.more ? h('div', { class: 'muted' }, 'Only the first 50 values are listed; the rest are left out.') : null,
          ),
        );
      }
    }
    return row;
  }

  function draw() {
    fill(
      fieldList,
      pb.fields.length ? null : h('div', { class: 'muted' }, 'This source has no columns.'),
      pb.fields.map(({ name: c, kind, table, summed, ...rest }, i) => [
        // A heading before the first field of each linked table.
        table && linkedHeading({ table, summed, ...rest }) !== linkedHeading(pb.fields[i - 1] || {})
          ? h('div', { class: 'pb-group' }, linkedHeading({ table, summed, ...rest }))
          : null,
        h(
          'div',
          { class: 'pb-field', 'data-field': c },
          h('span', { class: 'pb-field-name', title: kind }, c),
          h(
            'span',
            { class: 'pb-field-actions' },
            AREAS.filter(([key]) => key === 'values' || !summed).map(([key, title, letter]) => areaButton(key, title, letter, c, () => add(key, c))),
          ),
        ),
      ]),
      pb.calculated.length ? h('div', { class: 'pb-group' }, 'Calculated fields') : null,
      calculatedNames().map((c) =>
        h(
          'div',
          { class: 'pb-field', 'data-field': c },
          h('span', { class: 'pb-field-name', title: 'Worked out from the sums of its columns' }, c),
          h('span', { class: 'pb-field-actions' }, areaButton('values', 'Values', 'V', c, () => add('values', c))),
        ),
      ),
    );
    for (const [key, title] of AREAS) {
      fill(boxes[key], pb[key].length ? pb[key].map((item, i) => chip(key, title, item, i)) : h('div', { class: 'muted' }, 'None'));
    }
    drawCalculated();
    drawConditions();
    show(totals.parentElement, pb.rows.length > 0);
    show(onTop, pb.rows.length > 1 && totals.value === 'subtotals');
    show(totalColumn, pb.cols.length > 0);
    show(looks, pb.rows.length > 1);
    show(repeat, form.value !== 'compact');
  }

  async function loadFields() {
    const p = data.view.pipelines.find((x) => x.id === pb.source);
    if (!layout) nameBox.value = `Pivot of ${p ? pipelineLabel(p) : 'data'}`;
    Object.assign(pb, { fields: [], filters: [], rows: [], cols: [], values: [], sort: [], conditions: [], calculated: [] });
    draw();
    const r = await call('pivot_fields', { from: pb.source, ...(editing ? { pivot: editing.id } : {}) });
    if (r.kind !== 'pivot_fields') {
      fill(fieldList, h('div', { class: 'preview-warning' }, r.message || 'This source could not be read.'));
      return;
    }
    pb.fields = r.fields;
    if (layout) {
      const saved = layout;
      layout = null;
      await applyLayout(saved);
    }
    draw();
  }

  /** Puts a saved layout back in the areas; fields the source no longer has are left out. */
  async function applyLayout(saved) {
    pb.calculated = [...(saved.calculated || [])];
    const has = (c) => Boolean(baseField(pb.fields, c)) || calculatedNames().includes(c);
    const gone = [...saved.rows, ...saved.columns, ...saved.filters.map((f) => f.column), ...saved.values.map((v) => v.column).filter(Boolean)].filter((c) => !has(c));
    pb.rows = saved.rows.filter(has).map((column) => ({ column }));
    pb.cols = saved.columns.filter(has).map((column) => ({ column }));
    pb.values = saved.values
      .filter((v) => !v.column || has(v.column))
      .map((v) => ({ column: v.column || null, fn: v.function, format: v.format || '', ...(v.show ? { show: v.show } : {}) }));
    totals.value = saved.totals || 'grand';
    onTop.querySelector('input').checked = Boolean(saved.subtotals_on_top);
    totalColumn.querySelector('input').checked = Boolean(saved.total_column);
    form.value = saved.form || 'tabular';
    repeat.querySelector('input').checked = !saved.labels_once;
    blankLines.querySelector('input').checked = Boolean(saved.blank_lines);
    for (const f of saved.filters.filter((x) => has(x.column))) {
      const item = { column: f.column, values: null, ticked: new Set(), more: false, setting: f.setting };
      pb.filters.push(item);
      await listValues(item, f.keep.length ? f.keep : null);
    }
    for (const text of saved.sort || []) pb.sort.push(text);
    pb.conditions = [...(saved.conditions || [])];
    if (gone.length) toast(`The source no longer has ${[...new Set(gone)].join(', ')}, so ${gone.length === 1 ? 'it was' : 'they were'} left out.`);
  }
  sourceSel.addEventListener('change', () => {
    pb.source = sourceSel.value;
    itemCache.clear();
    loadFields();
  });

  const looks = h(
    'div',
    { id: 'pb-looks', class: 'pb-totals-row' },
    h('label', { class: 'pb-totals', title: 'How the table stands in the report, the PDF and the Word copy. The Calc table keeps every row and label.' }, caption('Layout in the report'), form),
    repeat,
    blankLines,
  );
  const body = h(
    'div',
    { class: 'pivot-builder' },
    h('div', { class: 'pb-top' }, h('label', null, caption('Source'), sourceSel), h('label', null, caption('Name'), nameBox)),
    h(
      'div',
      { class: 'pb-main' },
      h('div', { class: 'pivot-box' }, h('div', { class: 'panel-label' }, 'Fields'), fieldList),
      h(
        'div',
        { class: 'pb-areas' },
        AREAS.map(([key, title, letter]) =>
          h('div', { class: 'pivot-box' }, h('div', { class: 'panel-label' }, areaBadge(key, letter), ' ', title), boxes[key]),
        ),
      ),
    ),
    h(
      'div',
      { class: 'pivot-box', title: 'A column in a formula stands for its sum, so a margin is right in the totals too. You can use + - * / and brackets, and ABS, ROUND, FLOOR, CEIL, COALESCE and IF.' },
      h('div', { class: 'panel-label' }, 'Calculated fields'),
      calculatedList,
    ),
    h(
      'div',
      { class: 'pivot-box', title: 'Top, bottom and “where a value” leave labels out after everything is added up, so totals still count them. “By its label” leaves rows out before.' },
      h('div', { class: 'panel-label' }, 'Keep only'),
      conditionList,
    ),
    h('div', { class: 'pb-totals-row' }, h('label', { class: 'pb-totals' }, caption('Total rows'), totals), onTop, totalColumn),
    looks,
  );

  async function create(close, thenChart = false) {
    const name = nameBox.value.trim();
    if (!name) {
      toast('Give the pivot table a name.', 'error');
      return;
    }
    const rows = pb.rows.map((x) => x.column);
    const cols = pb.cols.map((x) => x.column);
    if (!rows.length && !cols.length && !pb.values.length) {
      toast('Put at least one field in Rows, Columns or Values.', 'error');
      return;
    }
    const filters = [];
    for (const f of pb.filters) {
      if (f.setting) {
        filters.push({ column: f.column, setting: f.setting });
        continue;
      }
      if (!f.values) {
        toast(`The values of ${f.column} are still loading.`, 'error');
        return;
      }
      if (!f.ticked.size) {
        toast(`Tick at least one value of ${f.column} to keep, or remove it from Filters.`, 'error');
        return;
      }
      // Nothing to keep by name: every value, those not listed too.
      const all = f.ticked.size === f.values.length && !f.more;
      filters.push({ column: f.column, keep: all ? [] : [...f.ticked].map((k) => JSON.parse(k)) });
    }
    const unfinished = pb.values.find((v) => v.show && v.show.kind.endsWith('difference_from') && !(v.show.field && v.show.item && v.show.item.trim()));
    if (unfinished) {
      toast(`Pick the field and type the item that ${summaryLabel({ ...unfinished, show: null })} is compared with.`, 'error');
      return;
    }
    const lost = pb.values.find((v) => v.show && v.show.kind === 'running_total' && !v.show.field);
    if (lost) {
      toast(`Put a field in Rows or Columns for ${summaryLabel({ ...lost, show: null })} to add up along.`, 'error');
      return;
    }
    const blank = pb.values.find((v) => v.format !== undefined && v.format !== '' && !v.format.trim());
    if (blank) {
      toast(`Type the number format of ${summaryLabel(blank)}, or pick another.`, 'error');
      return;
    }
    if (formula.name.trim() || formula.text.trim()) {
      toast('Press Add to keep the calculated field that you typed, or clear it.', 'error');
      return;
    }
    const ask = {
      from: pb.source,
      name,
      rows,
      columns: cols,
      values: pb.values.map(summaryLabel),
      filters,
      totals: totals.value,
      subtotals_on_top: rows.length > 1 && totals.value === 'subtotals' && isTicked(onTop),
      total_column: cols.length > 0 && isTicked(totalColumn),
      form: form.value,
      // The compact form has one label column: none repeats.
      ...(form.value === 'compact' ? {} : { repeat_labels: isTicked(repeat) }),
      blank_lines: rows.length > 1 && isTicked(blankLines),
      formats: pb.values.filter((v) => v.format).map((v) => `${summaryLabel(v)}: ${v.format}`),
      // One for a value or a field that was taken out goes with it.
      sort: pb.sort.filter((t) => {
        const f = sortField(t);
        const by = f && t.slice(f.length + 1).match(/^by (.*?)(, smallest first)?$/);
        return f && (!by || (rows.includes(f) && plainValues().includes(by[1])));
      }),
      conditions: pb.conditions,
      calculated_fields: pb.calculated,
    };
    const r = editing ? await callInOrder('change_pivot', { pivot: editing.id, ...ask }) : await callInOrder('add_pivot', ask);
    if (r.kind !== 'pivot_table') {
      toast(r.message, 'error');
      return;
    }
    for (const note of r.notes || []) toast(note);
    close();
    const id = r.view;
    data.view = await call('data_state');
    data.pipeline = id;
    data.offset = 0;
    data.upto = null;
    show($('step-form'), false);
    renderSources();
    renderSteps();
    loadPreview();
    if (editing) {
      emit('charts-changed');
      toast(`${name} is updated. Charts that read it are updated too; Calc tables filled from it update with Refresh all.`);
    } else if (!thenChart) {
      toast(`${name} is ready. Send to Calc to keep it as a table that refreshes.`);
    }
    if (thenChart) {
      // Labels from the first Rows field, a series for every other column.
      const category = rows.find((c) => r.columns.includes(c)) || '';
      emit('new-chart', { view: id, name, category, values: r.columns.filter((c) => !rows.includes(c) && !(r.total_columns || []).includes(c)) });
    }
  }

  dataDialog(
    editing ? 'Edit pivot' : 'Pivot table',
    body,
    editing ? [['Save pivot', create]] : [['Create pivot chart', (close) => create(close, true)], ['Create pivot table', create]],
  );
  $('modal-data-card').classList.add('wide');
  await loadFields();
}

// ---------------------------------------------------------------- Relationships

const CARDINALITY = { one_to_many: 'One to many', one_to_one: 'One to one' };

/**
 * Relationships (part 4b-7d), like Power BI's model view: link a column of
 * one table to a column of another once, and pivot tables, pivot charts
 * and the Related columns step read the other table's columns by
 * themselves, without a Merge step each time.
 */
async function relationshipsDialog() {
  if (!data.view) await loadData();
  if (!data.view || data.view.pipelines.length < 2) {
    toast('Add two tables to the Data panel first, then link them here.');
    return;
  }
  const v = data.view;
  const name = (id) => inputName({ pipeline: id });
  const links = v.relationships || [];
  const list = h(
    'div',
    { id: 'dd-rel-list', class: 'rel-list' },
    links.length
      ? links.map((r) =>
          h(
            'div',
            { class: 'rel-row', 'data-link': r.id },
            h(
              'span',
              { class: 'rel-text' },
              h('strong', null, `${name(r.many)}.${r.many_column}`),
              ' → ',
              h('strong', null, `${name(r.one)}.${r.one_column}`),
              h('span', { class: 'muted' }, ` · ${CARDINALITY[r.kind] || r.kind}${r.used_by.length ? ` · used by ${r.used_by.join(', ')}` : ''}`),
            ),
            stepButton('✕', `Remove the link between ${name(r.many)} and ${name(r.one)}`, async () => {
              const out = await callInOrder('data_remove_relationship', { relationship: r.id });
              if (out.kind !== 'data') {
                toast(out.message || 'The link was not removed.', 'error');
                return;
              }
              data.view = out;
              toast(`Removed the link between ${name(r.many)} and ${name(r.one)}.`);
              relationshipsDialog();
            }),
          ),
        )
      : h('div', { class: 'muted' }, 'No links yet. Pick two tables and the columns that match below.'),
  );

  const tables = v.pipelines;
  const tableSel = (id, chosen, label) =>
    h('select', { id, 'aria-label': label }, tables.map((p) => option(p.id, name(p.id), p.id === chosen)));
  const manySel = tableSel('dd-rel-many', data.pipeline || tables[0].id, 'Table with repeating values');
  const firstOther = tables.find((p) => p.id !== manySel.value);
  const oneSel = tableSel('dd-rel-one', firstOther ? firstOther.id : tables[0].id, 'Lookup table');
  const manyCol = h('select', { id: 'dd-rel-many-col', 'aria-label': 'Matching column of the first table' });
  const oneCol = h('select', { id: 'dd-rel-one-col', 'aria-label': 'Matching column of the lookup table' });
  const kind = choice('dd-rel-kind', CARDINALITY, 'one_to_many', 'How rows match');
  const status = h('div', { id: 'dd-rel-status', class: 'muted', role: 'status' }, '');
  const cols = {};
  const loadCols = async (first = false) => {
    for (const p of [manySel.value, oneSel.value]) if (!cols[p]) cols[p] = await columnsOf(p);
    const [a, b] = suggestPair(cols[manySel.value], cols[oneSel.value]);
    fill(manyCol, cols[manySel.value].map((c) => option(c, c, c === a)));
    fill(oneCol, cols[oneSel.value].map((c) => option(c, c, c === b)));
    status.textContent = first ? '' : 'Press Check match to see how well the columns match.';
  };
  manySel.addEventListener('change', () => loadCols());
  oneSel.addEventListener('change', () => loadCols());
  const pair = () => ({ many: manySel.value, many_column: manyCol.value, one: oneSel.value, one_column: oneCol.value });
  const check = async () => {
    const want = pair();
    if (want.many === want.one) {
      status.textContent = 'Pick two different tables to link.';
      return;
    }
    status.textContent = 'Checking…';
    const r = await call('data_check_relationship', want);
    status.textContent = r.kind === 'relationship_check' ? checkText(r, name(want.many), name(want.one), want.one_column) : r.message || 'The columns could not be checked.';
  };
  const add = async () => {
    const want = pair();
    if (!want.many_column || !want.one_column) {
      toast('Pick the matching column of each table.', 'error');
      return;
    }
    const r = await callInOrder('data_add_relationship', { ...want, kind: kind.value });
    if (r.kind !== 'data') {
      toast(r.message || 'The link was not saved.', 'error');
      return;
    }
    data.view = r;
    toast(`Linked ${name(want.many)} and ${name(want.one)}. Pivot tables on ${name(want.many)} now list the columns of ${name(want.one)}.`);
    relationshipsDialog();
  };
  const body = h(
    'div',
    { class: 'rel-dialog' },
    h('p', { class: 'muted' }, 'Link two tables once. Pivot tables, pivot charts and the Related columns step then read the other table’s columns without a Merge step.'),
    caption('Links'),
    list,
    caption('New link'),
    h(
      'div',
      { class: 'rel-form' },
      h('label', null, caption('Table with repeating values (many)'), manySel),
      h('label', null, caption('Its matching column'), manyCol),
      h('label', null, caption('Lookup table (one)'), oneSel),
      h('label', null, caption('Its matching column'), oneCol),
      h('label', null, caption('How rows match'), kind),
      h('button', { id: 'dd-rel-check', class: 'btn-subtle', type: 'button', onclick: check }, 'Check match'),
    ),
    status,
  );
  dataDialog('Relationships', body, [['Add link', add]]);
  $('modal-data-card').classList.add('wide');
  await loadCols(true);
}

// ---------------------------------------------------------------- SQL

/** The last text typed in the SQL box, kept while the app is open. */
let sqlText = '';
/** Function names for completion, asked for once. */
let sqlFunctions = null;
/** Has the open editor read the names of the views and columns again. */
let refreshEditor = null;

/**
 * A read-only SQL box. Views are read by their SQL names; the text is
 * checked in Rust before the data engine sees it, so a statement that
 * reads files or changes anything is refused there, not here.
 */
async function sqlQuery() {
  let t = await call('data_sql_tables');
  if (t.kind !== 'sql_tables') {
    toast(t.message || 'SQL is not available right now.', 'error');
    return;
  }
  if (!t.tables.length) {
    toast('Add a source first, then query it with SQL.');
    return;
  }
  if (!sqlFunctions) {
    const f = await call('data_sql_functions');
    sqlFunctions = f.kind === 'sql_functions' ? f.names : [];
  }
  const box = h('textarea', { id: 'dd-sql', rows: 6, spellcheck: 'false', 'aria-label': 'SQL', placeholder: `select * from ${t.tables[0].name}` });
  box.value = sqlText;
  // Columns of the views named in the text, looked up with DESCRIBE (checked
  // like any other statement) and kept until the dialog closes or SQL
  // changes a table.
  let columns = new Map();
  const ctx = () => ({ tables: t.tables.map((x) => ({ name: x.name, kind: x.view ? 'view' : 'table' })), columns, functions: sqlFunctions });
  const wantColumns = async (text) => {
    const known = new Set(t.tables.map((x) => x.name.toLowerCase()));
    for (const name of tablesIn(text, known)) {
      if (columns.has(name)) continue;
      const cache = columns;
      cache.set(name, []);
      const d = await call('data_sql_run', { sql: `describe ${name}`, timeout_secs: 10 });
      if (d.kind === 'sql_result') cache.set(name, d.rows.map((r) => r[0]).filter(Boolean));
    }
  };
  const editor = sqlEditor(box, ctx, wantColumns);
  editor.el.classList.add('sql-main');
  const limit = h('input', { id: 'dd-sql-timeout', type: 'number', min: 5, max: 300, value: String(t.timeout_secs), 'aria-label': 'Time limit in seconds' });
  const status = h('p', { id: 'dd-sql-status', class: 'muted', role: 'status' }, 'Ctrl+Enter runs the query, or just the selected part.');
  const result = h('div', { id: 'dd-sql-result', class: 'summary-scroll sql-result' });
  const insert = (name) => {
    const at = box.selectionStart ?? box.value.length;
    editor.put(name, at, box.selectionEnd ?? at);
    box.focus();
    wantColumns(box.value);
  };
  const names = h('div', { id: 'dd-sql-tables', class: 'sql-tables' });
  const undo = h('button', { id: 'dd-sql-undo', class: 'btn-subtle btn-xs', type: 'button', title: 'Undo the last change to a SQL table or view' }, 'Undo last change');
  const logBtn = h('button', { id: 'dd-sql-log', class: 'btn-subtle btn-xs', type: 'button', title: 'Show the change log saved in this file' }, 'Change log');
  const historyBtn = h('button', { id: 'dd-sql-history', class: 'btn-subtle btn-xs', type: 'button', title: 'Statements run here, saved in this file' }, 'History');
  const showTables = (list) => {
    t = list;
    fill(
      names,
      t.tables.map((x) =>
        h(
          'button',
          {
            class: `btn-subtle btn-xs mono${x.owned ? ' sql-owned' : ''}${x.view ? ' sql-view' : ''}`,
            type: 'button',
            title: `${x.shown}${x.owned ? ' (SQL table: you can change it)' : x.view ? ' (saved SQL view: replace it with CREATE OR REPLACE VIEW)' : ''}: click to insert`,
            onclick: () => insert(x.name),
          },
          x.name,
        ),
      ),
    );
    undo.disabled = !t.can_undo;
    logBtn.textContent = t.log_entries ? `Change log (${t.log_entries})` : 'Change log';
    historyBtn.textContent = t.history_entries ? `History (${t.history_entries})` : 'History';
  };
  showTables(t);
  const showNames = async () => {
    const list = await call('data_sql_tables');
    if (list.kind === 'sql_tables') showTables(list);
  };
  const refresh = async () => {
    if (!box.isConnected) return;
    await showNames();
    columns = new Map();
    editor.refresh();
    wantColumns(box.value);
  };
  refreshEditor = refresh;
  const changed = async (r) => {
    status.className = 'muted';
    status.textContent = r.message;
    fill(result);
    await refresh();
    await loadData();
  };
  undo.onclick = async () => {
    const r = await call('data_sql_undo');
    if (r.kind === 'sql_changed') await changed(r);
    else {
      status.className = 'sql-error';
      status.textContent = r.message || 'Nothing to undo.';
    }
  };
  const showLog = async () => {
    const r = await call('data_sql_log');
    if (r.kind !== 'sql_log') {
      status.className = 'sql-error';
      status.textContent = r.message || 'The change log could not be read.';
      return;
    }
    status.className = 'muted';
    status.textContent = r.entries.length ? `${r.entries.length} change${r.entries.length === 1 ? '' : 's'} saved in this file, newest first.` : 'No changes yet.';
    if (!r.entries.length) {
      fill(result);
      return;
    }
    fill(
      result,
      h(
        'table',
        { id: 'dd-sql-log-table', class: 'excel-grid' },
        h('thead', null, h('tr', null, ['When', 'Table', 'Rows', 'Statement'].map((c) => h('th', null, c)))),
        h(
          'tbody',
          null,
          r.entries.map((e) =>
            h(
              'tr',
              null,
              h('td', null, e.at),
              h('td', { class: 'mono' }, e.table),
              h('td', null, e.rows === null || e.rows === undefined ? '' : String(e.rows)),
              h('td', { class: 'mono', title: `Before ${e.before || 'none'} · after ${e.after || 'none'}` }, e.statement),
            ),
          ),
        ),
      ),
      h(
        'button',
        {
          id: 'dd-sql-clear-log',
          class: 'btn-subtle btn-xs',
          type: 'button',
          onclick: async () => {
            const c = await call('data_sql_clear_log');
            if (c.kind === 'error') toast(c.message, 'error');
            await refresh();
            await showLog();
          },
        },
        'Clear log',
      ),
    );
  };
  logBtn.onclick = showLog;
  const showHistory = async () => {
    const r = await call('data_sql_history');
    const entries = r.kind === 'sql_history' ? r.entries : [];
    status.className = 'muted';
    status.textContent = entries.length
      ? 'Click a statement to put it back in the editor. They are saved with this file, so anyone you send it to can read them; the results are not kept.'
      : 'Nothing run yet. Statements you run are kept here and saved with this file, without their results.';
    fill(
      result,
      entries.length
        ? h(
            'div',
            { id: 'dd-sql-history-list' },
            entries.map((q) =>
              h('button', { class: 'btn-subtle btn-xs', type: 'button', title: `Run on ${new Date(q.at).toLocaleString()}. Put this back in the editor.`, onclick: () => editor.put(q.sql) }, q.sql),
            ),
          )
        : null,
      entries.length ? h('button', { id: 'dd-sql-clear-history', class: 'btn-subtle btn-xs', type: 'button', onclick: clearHistory }, 'Clear history') : null,
    );
  };
  const clearHistory = async () => {
    const r = await call('data_sql_clear_history');
    if (r.kind === 'error') toast(r.message, 'error');
    await refresh();
    await showHistory();
    if (!page) absorb(await call('state'));
  };
  historyBtn.onclick = showHistory;
  const tidyBtn = h('button', { id: 'dd-sql-format', class: 'btn-subtle btn-xs', type: 'button', title: 'Put each clause on its own line and keywords in capitals. Ctrl+Z takes it back.' }, 'Tidy up');
  tidyBtn.onclick = () => {
    const a = box.selectionStart;
    const b = box.selectionEnd;
    const part = a !== b;
    const tidy = formatSql(part ? box.value.slice(a, b) : box.value);
    editor.put(tidy, part ? a : 0, part ? b : box.value.length);
    if (part) box.setSelectionRange(a, a + tidy.length);
    box.focus();
  };
  let running = false;
  const run = async () => {
    if (running) return;
    sqlText = box.value;
    // With part of the text selected, only that part runs.
    const a = box.selectionStart;
    const b = box.selectionEnd;
    const part = a !== b && box.value.slice(a, b).trim() ? box.value.slice(a, b) : null;
    const sql = part ?? sqlText;
    if (!sql.trim()) {
      status.textContent = 'Type a query first.';
      return;
    }
    const secs = Math.min(300, Math.max(5, Math.round(Number(limit.value) || t.timeout_secs)));
    running = true;
    editor.close();
    editor.clearError();
    status.className = 'muted';
    status.textContent = part ? 'Running the selected part…' : 'Running…';
    const r = await call('data_sql_run', { sql, timeout_secs: secs, keep: true });
    running = false;
    if (r.kind === 'sql_changed') {
      await changed(r);
      return;
    }
    await showNames();
    if (r.kind !== 'sql_result') {
      status.className = 'sql-error';
      status.textContent = r.message || 'The query could not run.';
      editor.showError(r.message, part ? a : 0);
      fill(result);
      return;
    }
    const n = r.total.toLocaleString();
    const shown = r.rows.length < r.total ? `, first ${r.rows.length.toLocaleString()} shown` : '';
    status.textContent = `${n} row${r.total === 1 ? '' : 's'}${shown} · ${r.millis.toLocaleString()} ms${part ? ' · selected part only' : ''}`;
    fill(
      result,
      h(
        'table',
        { class: 'excel-grid' },
        h('thead', null, h('tr', null, r.columns.map((c, i) => h('th', { title: r.types[i] || '' }, c)))),
        h(
          'tbody',
          null,
          r.rows.map((row) => h('tr', null, row.map((v) => h('td', { class: v === null ? 'muted' : null }, v === null ? '' : v)))),
        ),
      ),
    );
  };
  box.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      run();
    }
  });
  const sqlHelp = h(
    'p',
    { id: 'dd-sql-help', class: 'muted sql-help', hidden: true },
    'Read your views with SELECT, WITH, VALUES, DESCRIBE or SUMMARIZE. Make your own SQL table with CREATE TABLE, then change it with INSERT, UPDATE, DELETE, ALTER or DROP. Save a query as a view that stays up to date with CREATE VIEW name AS SELECT ..., and remove it with DROP VIEW. Pasted and linked data stay read-only. Click a name to insert it; bold names are SQL tables, italic names are saved views. Ctrl+F finds and replaces in the text, and Ctrl+Z takes back any change to it, also Tidy up. The statements you run are kept under History, in this file.',
  );
  const helpBtn = h(
    'button',
    { id: 'dd-sql-help-btn', class: 'btn-subtle btn-xs', type: 'button', title: 'How to use the SQL editor', 'aria-expanded': 'false', 'aria-controls': 'dd-sql-help' },
    '?',
  );
  helpBtn.onclick = () => {
    const show = sqlHelp.hidden;
    sqlHelp.hidden = !show;
    helpBtn.setAttribute('aria-expanded', show ? 'true' : 'false');
    // The help takes the room from the results while it shows.
    result.classList.toggle('sql-result-short', show);
  };
  const popOut = popOutButton('sql', {});
  popOut.closeWith(
    dataDialog(
      'SQL Editor',
      h(
        'div',
        { class: 'sql-box' },
        sqlHelp,
        names,
        editor.el,
        editor.strip,
        h('div', { class: 'sql-bar' }, h('label', null, caption('Time limit (seconds)'), limit), status, findButton(editor), tidyBtn, historyBtn, undo, logBtn, helpBtn, popOut.btn),
        result,
      ),
      [['Run', () => run()]],
    ),
  );
  $('modal-data-card').classList.add('wide');
  box.focus();
}

// ---------------------------------------------------------------- Steps Editor

/** Words of the step text, coloured and offered as you type. */
const STEP_WORDS = [
  'filter', 'select', 'drop', 'rename', 'add', 'column', 'group', 'by', 'join', 'inner', 'left', 'right', 'full', 'asof',
  'on', 'take', 'pivot', 'values', 'using', 'rows', 'distinct', 'sort', 'desc', 'asc', 'limit', 'append', 'source', 'view',
  'unpivot', 'into', 'change', 'type', 'to', 'number', 'whole', 'text', 'date', 'true', 'or', 'false', 'fill', 'down',
  'split', 'at', 'replace', 'with', 'in', 'and', 'not', 'is', 'null', 'as', 'case', 'when', 'then', 'else', 'end', 'over',
  'partition', 'order', 'grand', 'total', 'subtotals', 'top', 'match_case', 'related', 'reverse', 'calculate',
];
/** Functions a step line may call (the same list the step forms use). */
const STEP_FUNCTIONS = [
  'ABS', 'ROUND', 'FLOOR', 'CEIL', 'UPPER', 'LOWER', 'TRIM', 'LENGTH', 'CONCAT', 'COALESCE', 'YEAR', 'MONTH', 'DAY',
  'TO_NUMBER', 'TO_TEXT', 'TO_DATE', 'QUARTER', 'MONTH_END', 'MONTH_NAME', 'WEEKDAY_NAME', 'EXTRACT_PATTERN',
  'CONTAINS', 'STARTS_WITH', 'ENDS_WITH', 'MATCHES', 'COUNT', 'SUM', 'AVG', 'MIN', 'MAX', 'MEDIAN',
  'RUNNING_TOTAL', 'RANK', 'ROW_NUMBER', 'PERCENT_OF_TOTAL', 'PREVIOUS', 'NEXT', 'SETTING', 'IF', 'FORMULA',
];
const STEP_EXAMPLES = [
  "FILTER Amount > 100 AND Branch IN ('Dhaka', 'Khulna');",
  "FILTER CONTAINS(Name, 'ltd') OR Code IS NULL;",
  "FILTER Period = SETTING('Period');",
  'SELECT Branch, Amount;   DROP Notes;   RENAME Amt AS Amount;',
  "ADD COLUMN Tax = Amount * 0.15;   ADD COLUMN Size = CASE WHEN Amount > 1000 THEN 'big' ELSE 'small' END;",
  'ADD COLUMN Running = RUNNING_TOTAL(Amount) OVER (PARTITION BY Branch ORDER BY Date);',
  'GROUP BY Branch:',
  '    SUM(Amount) AS Total,',
  '    COUNT(*) AS Rows',
  '    WITH GRAND TOTAL;',
  'GROUP BY Branch: FORMULA(Margin) AS Margin CALCULATE Margin = (Sales - Cost) / Sales;',
  'JOIN LEFT branches ON Branch = Code TAKE Region, Manager AS Boss;   APPEND other_view;',
  "PIVOT Month VALUES ('Jan' AS Jan, 'Feb' AS Feb) USING SUM(Amount) ROWS Branch;",
  "PIVOT Month VALUES ('Jan' AS Jan) USING SUM(Amount) TOTAL AS (Sum) ROWS Region, Branch WITH SUBTOTALS ON TOP;",
  'UNPIVOT Jan, Feb INTO Month, Amount;   SORT BY Total DESC;   LIMIT 100;   DISTINCT;',
  "CHANGE TYPE Amount TO NUMBER;   FILL DOWN Branch;   SPLIT Code AT '-' INTO Part1, Part2;",
  'REPLACE NULL WITH 0 IN Jan, Feb;',
  '-- SORT BY Amount;   (a step whose lines all start with -- is switched off)',
]

/**
 * The Steps Editor (like Power Query's Advanced Editor): the view's Applied
 * Steps as text, each step ending with ;. Saving sends the text to Rust,
 * which reads each step into a typed step with the same checks as the step
 * forms; a line it cannot read is named and nothing changes. The text never
 * runs as SQL.
 */
async function stepsEditor() {
  const p = currentPipeline();
  if (!p) {
    toast('Pick a source first; its Applied Steps open here as text.');
    return;
  }
  const r = await call('data_steps_text', { pipeline: p.id });
  if (r.kind !== 'steps_text') {
    toast(r.message || 'The steps could not be shown as text.', 'error');
    return;
  }
  // Columns to suggest: the source's and the view's after every step.
  const cols = new Set(data.rows && data.pipeline === p.id ? data.rows.columns : []);
  const readColumns = async () => {
    const first = await call('data_preview', { pipeline: p.id, offset: 0, limit: 1, upto: 0 });
    if (first.kind === 'rows') first.columns.forEach((c) => cols.add(c));
  };
  await readColumns();
  let { views } = r;
  const box = h('textarea', { id: 'dd-steps-text', rows: 12, spellcheck: 'false', 'aria-label': 'Applied Steps, each ending with a semicolon' });
  box.value = r.text;
  const ctx = () => ({
    tables: views.map((name) => ({ name, kind: 'view' })),
    columns: new Map(),
    functions: STEP_FUNCTIONS,
    keywords: STEP_WORDS,
    always: [...cols],
  });
  const editor = sqlEditor(box, ctx);
  editor.el.classList.add('steps-editor');
  const status = h('p', { id: 'dd-steps-status', class: 'muted', role: 'status' }, 'End each step with ;. Ctrl+Enter saves. Nothing changes until you save.');
  const showLineError = (message) => {
    status.className = 'sql-error';
    status.textContent = message;
    const m = /^Line (\d+):/.exec(message);
    if (m) editor.showError(`Line: ${m[1]}, Column: 1`);
  };
  const tidyBtn = h('button', { id: 'dd-steps-tidy', class: 'btn-subtle btn-xs', type: 'button', title: 'Lay the steps out tidily: a long step over several lines' }, 'Tidy up');
  tidyBtn.onclick = async () => {
    editor.close();
    editor.clearError();
    const out = await call('data_tidy_steps_text', { pipeline: p.id, text: box.value });
    if (out.kind !== 'steps_text') {
      showLineError(`${out.message || 'The steps could not be tidied.'} Nothing was changed.`);
      return;
    }
    editor.put(out.text);
    box.focus();
    status.className = 'muted';
    status.textContent = 'Tidied. Nothing is saved until you press Save.';
  };
  let saving = false;
  let saved = box.value;
  const save = async (close) => {
    if (saving) return;
    saving = true;
    editor.close();
    editor.clearError();
    const out = await callInOrder('data_set_steps_text', { pipeline: p.id, text: box.value });
    saving = false;
    if (out.kind === 'error') {
      showLineError(`${out.message || 'The steps could not be saved.'} Nothing was changed.`);
      return;
    }
    data.view = out;
    data.offset = 0;
    data.upto = null;
    if (!page) {
      renderSources();
      renderSteps();
      loadPreview();
    }
    saved = box.value;
    if (close) close();
    const n = (currentPipeline()?.steps || []).length;
    toast(`Applied Steps saved: ${n} step${n === 1 ? '' : 's'}.`);
  };
  let closeDialog = null;
  box.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      save(closeDialog);
    }
  });
  const help = h(
    'details',
    { id: 'dd-steps-help', class: 'steps-help' },
    h('summary', null, 'How to write steps'),
    h(
      'p',
      { class: 'muted' },
      'Put column names with spaces or other letters in double quotes, like "Due date", and text in single quotes. Join and Append name other views by the names below. Only the functions the step forms offer can be used.',
    ),
    h('pre', { class: 'mono steps-examples' }, STEP_EXAMPLES.join('\n')),
  );
  const viewList = h('p', { id: 'dd-steps-views', class: 'muted' });
  const showViews = () => {
    show(viewList, views.length > 0);
    fill(viewList, 'Other views: ', h('span', { class: 'mono' }, views.join(', ')));
  };
  showViews();
  refreshEditor = async () => {
    if (!box.isConnected) return;
    const now = await call('data_steps_text', { pipeline: p.id });
    if (now.kind !== 'steps_text') return;
    views = now.views;
    showViews();
    await readColumns();
    editor.refresh();
  };
  const popOut = popOutButton('steps', { pipeline: p.id }, () => {
    if (box.value === saved) return true;
    status.className = 'sql-error';
    status.textContent = 'Save your changes first, then pop the editor out.';
    return false;
  });
  closeDialog = dataDialog(
    page ? `Steps Editor · ${inputName({ pipeline: p.id })}` : 'Steps Editor',
    h(
      'div',
      { class: 'sql-box' },
      h('p', { class: 'muted' }, `The Applied Steps of ${inputName({ pipeline: p.id })}. Each step ends with ; and may run over several lines. A step whose lines all start with -- is switched off.`),
      p.pivot
        ? h('p', { id: 'dd-steps-pivot', class: 'muted' }, 'This view was made with the pivot table builder. If you change its steps here, Edit pivot can no longer open it.')
        : null,
      editor.el,
      editor.strip,
      h('div', { class: 'sql-bar' }, status, findButton(editor), tidyBtn, popOut.btn),
      viewList,
      help,
    ),
    [['Save', (close) => save(close)]],
  );
  popOut.closeWith(closeDialog);
  $('modal-data-card').classList.add('wide');
  box.focus();
}

/**
 * Starts this page as a pop-out editor window: `kind` is "sql" or "steps",
 * and `pipeline` the view whose steps the Steps Editor shows. The main
 * window can later ask for another view's steps (`__dgOpenSteps`).
 */
export async function startEditorPage(kind, pipeline) {
  page = { kind };
  // The desktop shell calls this when the other windows changed the data.
  // Calc's own edits don't, so the names are also read on coming back here.
  globalThis.__dgDataChanged = () => refreshEditor?.();
  window.addEventListener('focus', globalThis.__dgDataChanged);
  if (kind === 'sql') {
    await sqlQuery();
  } else {
    globalThis.__dgOpenSteps = (id) => openStepsPage(id);
    await openStepsPage(pipeline);
  }
  if ($('modal-data').classList.contains('hidden')) {
    dataDialog(kind === 'sql' ? 'SQL Editor' : 'Steps Editor', h('p', { class: 'muted' }, 'Add a source in the Data panel first, then pop the editor out again.'));
  }
}

async function openStepsPage(id) {
  const r = await call('data_state');
  if (r.kind !== 'data') return;
  data.view = r;
  data.pipeline = id;
  if (currentPipeline()) await stepsEditor();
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
  show($('btn-show-all-steps'), data.upto !== null);
  const r = await call('data_preview', { pipeline: p.id, offset: data.offset, limit: LIMIT, upto: data.upto });
  if (r.kind !== 'rows') {
    data.rows = null;
    $('duckdb-row-header').textContent = '';
    fill(grid, h('div', { class: 'preview-warning' }, r.message || 'This step list could not run.'));
    return;
  }
  data.rows = r;
  const at = data.upto === null ? '' : data.upto === 0 ? ' · before any step' : ` · after step ${data.upto}`;
  $('duckdb-row-header').textContent = `${r.total.toLocaleString()} rows · showing ${r.total ? r.offset + 1 : 0}–${r.offset + r.rows.length}${at}`;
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
  if (r.kind !== 'data') return;
  data.view = r;
  const added = r.pipelines[r.pipelines.length - 1];
  absorb(await call('state'));
  if (added && !(await pickColumns(added))) {
    // Cancelled: the file is not added after all.
    const out = await callInOrder('data_remove_source', { source: added.input });
    if (out.kind === 'data') data.view = out;
    absorb(await call('state'));
    toast('The file was not added.');
  } else if (added) {
    data.pipeline = added.id;
  }
  data.offset = 0;
  data.upto = null;
  renderSources();
  renderSteps();
  loadPreview();
}

// ---------------------------------------------------------------- column picker

/** Rows read to show a file's columns and a few of their values. */
const PICK_ROWS = 200;

/**
 * Shows a newly picked file's columns before it is added: keep or leave out
 * each one, rename it, change its type, with a few of its values to go by.
 * Resolves `true` once the choices are saved as the view's first Applied
 * Steps, or `false` when cancelled.
 */
async function pickColumns(added) {
  const rows = await call('data_preview', { pipeline: added.id, offset: 0, limit: PICK_ROWS, upto: 0 });
  // A file that cannot be read shows its error in the panel as before.
  if (rows.kind !== 'rows' || !rows.columns.length) return true;
  const cols = rows.columns.map((name, i) => ({
    name,
    raw: rows.types[i] || '',
    detected: detectedType(rows.types[i]),
    type: detectedType(rows.types[i]),
    keep: true,
    rename: '',
    samples: sampleValues(rows.rows, i),
  }));
  const status = h('p', { id: 'dd-pick-status', class: 'muted', role: 'status' });
  const count = () => {
    const n = cols.filter((c) => c.keep).length;
    status.className = 'muted';
    status.textContent = `${n} of ${cols.length} column${cols.length === 1 ? '' : 's'} kept.`;
  };
  const boxes = [];
  const list = h(
    'div',
    { id: 'dd-pick-list', class: 'pick-list', role: 'list' },
    cols.map((c, i) => {
      const keep = h('input', { type: 'checkbox', class: 'pick-keep', 'aria-label': `Keep ${c.name}` });
      keep.checked = true;
      keep.onchange = () => {
        c.keep = keep.checked;
        row.classList.toggle('left-out', !c.keep);
        count();
      };
      boxes.push(keep);
      const rename = h('input', { type: 'text', class: 'pick-rename', hidden: true, maxlength: 128, 'aria-label': `New name for ${c.name}`, placeholder: c.name });
      rename.oninput = () => (c.rename = rename.value.trim());
      const renameBtn = h('button', { class: 'btn-subtle btn-xs pick-rename-btn', type: 'button', title: `Rename ${c.name}` }, 'Rename');
      renameBtn.onclick = () => {
        rename.hidden = !rename.hidden;
        if (rename.hidden) {
          rename.value = '';
          c.rename = '';
        } else {
          rename.value = c.name;
          rename.focus();
          rename.select();
        }
      };
      const choices = Object.entries(TYPES).map(([value, label]) => option(value, label, value === c.type));
      if (!c.detected) choices.unshift(option('', `As read (${c.raw.toLowerCase() || 'unknown'})`, true));
      const type = h('select', { class: 'pick-type', 'aria-label': `Type of ${c.name}` }, choices);
      type.onchange = () => (c.type = type.value || null);
      const samples = h('span', { class: 'pick-samples mono', title: c.samples.join(', ') }, c.samples.length ? c.samples.join(' · ') : '(empty)');
      const row = h(
        'div',
        { class: 'pick-row', role: 'listitem', dataset: { column: String(i) } },
        h('label', { class: 'pick-name' }, keep, h('span', { class: 'mono' }, c.name)),
        renameBtn,
        rename,
        type,
        samples,
      );
      return row;
    }),
  );
  const all = (on) => {
    for (const [i, b] of boxes.entries()) {
      b.checked = on;
      cols[i].keep = on;
      b.closest('.pick-row').classList.toggle('left-out', !on);
    }
    count();
  };
  const bar = h(
    'div',
    { class: 'pick-bar' },
    h('button', { id: 'dd-pick-all', class: 'btn-subtle btn-xs', type: 'button', onclick: () => all(true) }, 'Include All'),
    h('button', { id: 'dd-pick-none', class: 'btn-subtle btn-xs', type: 'button', onclick: () => all(false) }, 'Exclude All'),
    status,
  );
  count();
  const name = inputName({ pipeline: added.id });
  return new Promise((resolve) => {
    let busy = false;
    dataDialog(
      `Columns of ${name}`,
      h(
        'div',
        { class: 'pick-box' },
        h('p', { class: 'muted' }, `Choose the columns to bring in. Each type is the one DocuGrid read from the file; the values are a few picked at random from its first ${PICK_ROWS} rows. Your choices become the first Applied Steps, so you can change them later.`),
        bar,
        list,
      ),
      [
        [
          'Add file',
          async (close) => {
            if (busy) return;
            if (!cols.some((c) => c.keep)) {
              status.className = 'sql-error';
              status.textContent = 'Keep at least one column, or press Cancel.';
              return;
            }
            const steps = pickedSteps(cols);
            if (steps.length) {
              busy = true;
              const out = await callInOrder('data_set_steps', { pipeline: added.id, steps, off: [] });
              busy = false;
              if (out.kind === 'error') {
                status.className = 'sql-error';
                status.textContent = `${out.message} Nothing was added yet.`;
                return;
              }
              data.view = out;
              absorb(await call('state'));
            }
            close();
            resolve(true);
          },
        ],
      ],
      () => resolve(false),
    );
    $('modal-data-card').classList.add('wide');
    list.querySelector('input').focus();
  });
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

function sendToCalc() {
  const p = currentPipeline();
  if (!p) return;
  const s = sourceOf(p);
  const suggestion = (p.tables[0] || p.name || (s ? s.display_name : 'Data')).replace(/\.[a-z]+$/i, '').replace(/[^A-Za-z0-9_]+/g, '_').replace(/^(\d)/, 'T$1');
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
  });
}

export function initData() {
  // Fold a side list to a thin strip to give the rows more room.
  for (const b of document.querySelectorAll('#view-data [data-fold]')) {
    b.addEventListener('click', () => {
      const panel = $(b.dataset.fold);
      panel.classList.toggle('folded');
      const open = !panel.classList.contains('folded');
      panel.querySelector(open ? '.panel-fold' : '.panel-unfold').focus();
    });
  }
  on('workspace', (name) => {
    if (name === 'data') loadData();
  });
  on('data-changed', () => {
    if (store.workspace === 'data') loadData();
    if (!$('modal-data').classList.contains('hidden')) refreshEditor?.();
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
  $('btn-send-to-calc').addEventListener('click', () => sendToCalc());
  $('btn-chart-from-data').addEventListener('click', () => {
    const p = currentPipeline();
    if (p) emit('new-chart', { view: p.id, name: p.name || '' });
  });
  $('step-add').addEventListener('change', (e) => {
    openStepForm(e.target.value);
    e.target.value = '';
  });
  $('step-form-cancel').addEventListener('click', () => show($('step-form'), false));
  $('btn-add-calc-source').addEventListener('click', useCalcTable);
  $('btn-data-summary').addEventListener('click', summarise);
  $('btn-pivot-builder').addEventListener('click', () => pivotBuilder());
  $('btn-edit-pivot').addEventListener('click', () => {
    const p = editablePivot();
    if (p) pivotBuilder(p.id);
    else toast('Pick a view made with the pivot table builder first.');
  });
  on('edit-pivot', async (id) => {
    if (!data.view) await loadData();
    pivotBuilder(id);
  });
  $('btn-show-all-steps').addEventListener('click', () => previewAt(Infinity));
  on('sql-query', sqlQuery);
  on('relationships', relationshipsDialog);
  $('btn-steps-editor').addEventListener('click', stepsEditor);
}
