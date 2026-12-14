// Tables & Calc workspace: navigator, grid, formula bar, impact panel.
import { call, callInOrder } from './ipc.js';
import { $, h, fill, show, toast, columnLetter } from './dom.js';
import { store, on, emit, absorb } from './store.js';
import { promptText } from './editor.js';

const PAGE_ROWS = 40;
const PAGE_COLS = 12;

const calc = {
  sheet: null,
  // Rows and columns count from 1, as in the workbook.
  top: 1,
  left: 1,
  rows: PAGE_ROWS,
  cells: [],
  sel: null, // { row, col }
  anchor: null, // range start for Shift+click
  table: null, // table under the selection
};

function tableAt(row, col) {
  if (!store.overview) return null;
  return (
    store.overview.tables.find(
      (t) =>
        t.sheet === calc.sheet &&
        row >= t.header_row &&
        row <= t.header_row + t.rows &&
        col >= t.left_col &&
        col < t.left_col + t.columns.length,
    ) || null
  );
}

export async function loadOverview() {
  const ov = await call('calc_overview');
  if (ov.kind !== 'calc_overview') return;
  store.overview = ov;
  if (!calc.sheet || !ov.sheets.some((s) => s.name === calc.sheet)) {
    const first = ov.sheets.find((s) => !s.hidden) || ov.sheets[0];
    calc.sheet = first ? first.name : null;
  }
  renderNavigator();
}

function navItem(label, meta, active, onclick, extra) {
  return h(
    'div',
    { class: `table-nav-item${active ? ' active' : ''}`, role: 'button', tabindex: '0', onclick, onkeydown: (e) => e.key === 'Enter' && onclick() },
    h('div', { class: 'nav-item-text' }, h('strong', null, label), meta ? h('div', { class: 'tabular muted' }, meta) : null),
    extra,
  );
}

function renderNavigator() {
  const ov = store.overview;
  const sheetRow = (s) => {
    const toggle = h(
      'button',
      {
        class: 'btn-subtle btn-xs',
        type: 'button',
        title: s.hidden ? 'Show in the navigator' : 'Hide in the background',
        onclick: async (e) => {
          e.stopPropagation();
          const r = await callInOrder('calc_set_sheet_hidden', { sheet: s.name, hidden: !s.hidden });
          if (r.kind === 'calc_overview') {
            store.overview = r;
            renderNavigator();
          } else if (r.kind === 'error') toast(r.message, 'error');
        },
      },
      s.hidden ? 'Show' : 'Hide',
    );
    const tables = ov.tables.filter((t) => t.sheet === s.name).map((t) => `${t.name} (${t.rows})`);
    return navItem(s.name, tables.join(' · ') || 'No tables', s.name === calc.sheet, () => selectSheet(s.name), toggle);
  };
  fill($('nav-shown-tables'), ov.sheets.filter((s) => !s.hidden).map(sheetRow));
  fill($('nav-hidden-tables'), ov.sheets.filter((s) => s.hidden).map(sheetRow));
}

function selectSheet(name) {
  calc.sheet = name;
  calc.top = 1;
  calc.left = 1;
  calc.rows = PAGE_ROWS;
  calc.sel = null;
  renderNavigator();
  loadGrid();
}

export async function loadGrid() {
  if (!calc.sheet) {
    fill($('calc-grid-container'), h('div', { class: 'empty-state' }, 'No sheets yet.'));
    return;
  }
  const r = await call('calc_cells', { sheet: calc.sheet, top: calc.top, left: calc.left, rows: calc.rows, cols: PAGE_COLS });
  if (r.kind !== 'calc_cells') {
    if (r.kind === 'error') toast(r.message, 'error');
    return;
  }
  calc.cells = r.cells;
  renderGrid();
}

function inRange(row, col) {
  if (!calc.sel) return false;
  const a = calc.anchor || calc.sel;
  return (
    row >= Math.min(a.row, calc.sel.row) &&
    row <= Math.max(a.row, calc.sel.row) &&
    col >= Math.min(a.col, calc.sel.col) &&
    col <= Math.max(a.col, calc.sel.col)
  );
}

function renderGrid() {
  const head = h(
    'tr',
    null,
    h('th', { class: 'row-num' }, ''),
    Array.from({ length: PAGE_COLS }, (_, c) => h('th', null, columnLetter(calc.left + c))),
  );
  const body = calc.cells.map((row, r) =>
    h(
      'tr',
      null,
      h('td', { class: 'row-num' }, String(calc.top + r)),
      row.map((cell, c) => {
        const R = calc.top + r;
        const C = calc.left + c;
        const t = tableAt(R, C);
        const cls = ['excel-cell-static'];
        if (cell.kind === 'number') cls.push('num');
        if (cell.kind === 'error') cls.push('cell-error');
        if (cell.formula) cls.push('excel-cell-formula');
        if (t && R === t.header_row) cls.push('cell-header');
        else if (t) cls.push('cell-in-table');
        if (inRange(R, C)) cls.push('cell-selected');
        return h(
          'td',
          {
            class: cls.join(' '),
            dataset: { row: R, col: C },
            title: cell.formula || null,
            onmousedown: (e) => selectCell(R, C, e.shiftKey),
            ondblclick: () => editCell(R, C),
          },
          cell.text,
        );
      }),
    ),
  );
  const table = h('table', { class: 'excel-grid', role: 'grid', 'aria-label': `Sheet ${calc.sheet}` }, h('thead', null, head), h('tbody', null, body));
  const more = h(
    'div',
    { class: 'grid-pager' },
    h('button', { class: 'btn-subtle', type: 'button', onclick: () => page(-PAGE_ROWS, 0), disabled: calc.top === 1 }, '↑ Rows'),
    h('button', { class: 'btn-subtle', type: 'button', onclick: () => page(PAGE_ROWS, 0) }, '↓ Rows'),
    h('button', { class: 'btn-subtle', type: 'button', onclick: () => page(0, -PAGE_COLS), disabled: calc.left === 1 }, '← Columns'),
    h('button', { class: 'btn-subtle', type: 'button', onclick: () => page(0, PAGE_COLS) }, '→ Columns'),
    h('button', { class: 'btn-subtle', type: 'button', onclick: addSheet }, '+ Sheet'),
  );
  fill($('calc-grid-container'), table, more);
}

function page(dr, dc) {
  calc.top = Math.max(1, calc.top + dr);
  calc.left = Math.max(1, calc.left + dc);
  loadGrid();
}

function cellAt(row, col) {
  const r = calc.cells[row - calc.top];
  return r ? r[col - calc.left] : null;
}

function selectCell(row, col, extend) {
  if (extend && calc.sel) {
    if (!calc.anchor) calc.anchor = calc.sel;
  } else calc.anchor = null;
  calc.sel = { row, col };
  const cell = cellAt(row, col);
  $('calc-cell-ref').textContent = `${columnLetter(col)}${row}`;
  $('calc-formula-display').value = cell ? cell.formula || (cell.kind === 'empty' ? '' : cell.text) : '';
  for (const td of document.querySelectorAll('#calc-grid-container td[data-row]')) {
    td.classList.toggle('cell-selected', inRange(Number(td.dataset.row), Number(td.dataset.col)));
  }
  const t = tableAt(row, col);
  if (t !== calc.table) {
    calc.table = t;
    renderImpact();
  }
}

function editCell(row, col) {
  const td = document.querySelector(`#calc-grid-container td[data-row="${row}"][data-col="${col}"]`);
  if (!td) return;
  const cell = cellAt(row, col);
  const input = h('input', { class: 'excel-cell-input', type: 'text', value: cell ? cell.formula || (cell.kind === 'empty' ? '' : cell.text) : '' });
  td.replaceChildren(input);
  input.focus();
  let done = false;
  const finish = (commit) => {
    if (done) return;
    done = true;
    if (commit) setCell(row, col, input.value);
    else renderGrid();
  };
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') finish(true);
    if (e.key === 'Escape') finish(false);
  });
  input.addEventListener('blur', () => finish(true));
}

async function setCell(row, col, input) {
  const r = await callInOrder('calc_set_cell', { sheet: calc.sheet, row, col, input });
  if (r.kind === 'error') {
    toast(r.message, 'error');
    renderGrid();
    return;
  }
  absorb(r);
  await loadOverview();
  await loadGrid();
  emit('calc-changed');
}

async function renderImpact() {
  const list = $('calc-impact-list');
  if (!calc.table) {
    fill(list, h('div', { class: 'muted' }, 'Select a cell in a table to see where the report uses it.'));
    return;
  }
  const r = await call('calc_referenced_by', { table: calc.table.name });
  if (r.kind !== 'referenced_by') return;
  fill(
    list,
    h('div', { class: 'panel-label' }, calc.table.name),
    calc.table.source ? h('div', { class: 'muted' }, 'Filled from the Data Panel') : null,
    r.uses.length ? r.uses.map((u) => h('div', { class: 'impact-item' }, u)) : h('div', { class: 'muted' }, 'Not used in the report yet.'),
    h(
      'button',
      { class: 'btn-subtle', type: 'button', onclick: () => emit('insert-table', calc.table.name) },
      'Insert this table in the report',
    ),
  );
}

export function addSheet() {
  promptText('New sheet name', '', async (name) => {
    if (!name) return;
    const r = await callInOrder('calc_add_sheet', { name });
    if (r.kind === 'error') toast(r.message, 'error');
    else {
      store.overview = r;
      selectSheet(name);
    }
  });
}

function chartFromSelection() {
  if (!calc.sel || !calc.table) {
    toast('Select some columns inside a table first.');
    return;
  }
  const a = calc.anchor || calc.sel;
  const t = calc.table;
  const from = Math.max(Math.min(a.col, calc.sel.col), t.left_col);
  const to = Math.min(Math.max(a.col, calc.sel.col), t.left_col + t.columns.length - 1);
  const columns = t.columns.slice(from - t.left_col, to - t.left_col + 1);
  emit('new-chart', { table: t.name, columns });
}

export function initCalc() {
  on('workspace', async (name) => {
    if (name !== 'calc') return;
    await loadOverview();
    await loadGrid();
    renderImpact();
  });
  on('document-loaded', () => {
    calc.sheet = null;
    store.overview = null;
  });
  on('calc-changed', () => {
    if (store.workspace === 'calc') loadOverview().then(loadGrid);
  });
  on('open-table', async (name) => {
    emit('show-workspace', 'calc');
    await loadOverview();
    const t = store.overview.tables.find((x) => x.name.toLowerCase() === String(name).toLowerCase());
    const sheet = t ? t.sheet : store.overview.sheets.find((s) => s.name === name)?.name;
    if (!sheet) {
      toast(`There is no table or sheet named ${name}.`, 'error');
      return;
    }
    calc.sheet = sheet;
    calc.top = t ? Math.max(1, t.header_row - 1) : 1;
    calc.left = t ? Math.max(1, t.left_col - 1) : 1;
    renderNavigator();
    await loadGrid();
    if (t) selectCell(t.header_row, t.left_col, false);
  });
  $('calc-formula-display').addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && calc.sel) setCell(calc.sel.row, calc.sel.col, e.target.value);
  });
  $('btn-chart-from-selection').addEventListener('click', chartFromSelection);
  show($('calc-grid-container'), true);
}

export { calc };
