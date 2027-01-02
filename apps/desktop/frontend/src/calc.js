// Tables & Calc workspace: navigator, grid, formula bar, name box, impact
// panel and every Calc command the ribbon offers.
//
// Every change goes to Rust as one typed request and comes back as one
// undo step. The grid keeps only what is on screen.
import { call, callInOrder } from './ipc.js';
import { $, h, fill, show, toast, columnLetter, placeNear, popMenu } from './dom.js';
import { store, on, emit, absorb } from './store.js';
import { colorPanel } from './colorpicker.js';
import { applyLook, LINE_NAMES, spansIn } from './celllook.js';
import { promptText, setDocument } from './editor.js';
import { attachFormulaHelp, hideFormulaHelp } from './fxhelp.js';
import { pivotFigureAt, showRowsBehind } from './rowsbehind.js';
import { BY_GROUP, FUNCTIONS, MAIN_GROUPS, MORE_GROUPS, syntaxText } from './functions.js';

const PAGE_ROWS = 40;
const PAGE_COLS = 12;
const MAX_PASTE = 10000;
const HEX = /^#[0-9A-Fa-f]{6}$/;

const calc = {
  sheet: null,
  back: null, // document block to go back to (opened from a table block)
  // Rows and columns count from 1, as in the workbook.
  top: 1,
  left: 1,
  rows: PAGE_ROWS,
  view: null, // the last calc_cells answer
  sel: null, // { row, col }
  anchor: null, // range start for Shift+click
  table: null, // table under the selection
  editing: null, // { row, col, input }
  dragging: null, // 'select' or 'point' while the mouse button is down
  point: null, // { input, start, end, from } while a formula picks cells
  holdEdit: false, // a cell edit stays open while the Insert function box is up
  clip: null, // { text, sheet, range, cut }: cells copied in Calc, held in Rust for a paste
};

// ------------------------------------------------------------ helpers

function tableAt(row, col, sheet = calc.sheet) {
  if (!store.overview) return null;
  return (
    store.overview.tables.find(
      (t) =>
        t.sheet === sheet &&
        row >= t.header_row &&
        row <= t.header_row + t.rows &&
        col >= t.left_col &&
        col < t.left_col + t.columns.length,
    ) || null
  );
}

/** The merged cell over a cell, or null. */
function mergeAt(row, col) {
  const merges = calc.view?.sheet === calc.sheet ? calc.view.merges || [] : [];
  return merges.find((m) => row >= m.top && row <= m.bottom && col >= m.left && col <= m.right) || null;
}

/** The cell to select for `row`, `col`: the first one of a merged cell. */
function firstOf(row, col) {
  const m = mergeAt(row, col);
  return m ? { row: m.top, col: m.left } : { row, col };
}

/** `r`, larger where a merged cell sticks out of it. Whole rows and columns
 * stay as they are. */
function withWholeMerges(r) {
  if (r.right - r.left >= 16383 || r.bottom - r.top >= 1048575) return r;
  const merges = calc.view?.sheet === calc.sheet ? calc.view.merges || [] : [];
  const out = { ...r };
  for (let grown = true; grown; ) {
    grown = false;
    for (const m of merges) {
      if (m.top > out.bottom || m.bottom < out.top || m.left > out.right || m.right < out.left) continue;
      if (m.top >= out.top && m.bottom <= out.bottom && m.left >= out.left && m.right <= out.right) continue;
      out.top = Math.min(out.top, m.top);
      out.left = Math.min(out.left, m.left);
      out.bottom = Math.max(out.bottom, m.bottom);
      out.right = Math.max(out.right, m.right);
      grown = true;
    }
  }
  return out;
}

/** The selection as { top, left, bottom, right }, merged cells whole. */
function selRange() {
  if (!calc.sel) return null;
  const a = calc.anchor || calc.sel;
  return withWholeMerges({
    top: Math.min(a.row, calc.sel.row),
    left: Math.min(a.col, calc.sel.col),
    bottom: Math.max(a.row, calc.sel.row),
    right: Math.max(a.col, calc.sel.col),
  });
}

function rangeText(r) {
  const a = `${columnLetter(r.left)}${r.top}`;
  return r.top === r.bottom && r.left === r.right ? a : `${a}:${columnLetter(r.right)}${r.bottom}`;
}

function absolute(r) {
  const one = (row, col) => `$${columnLetter(col)}$${row}`;
  return r.top === r.bottom && r.left === r.right ? one(r.top, r.left) : `${one(r.top, r.left)}:${one(r.bottom, r.right)}`;
}

function quoteSheet(name) {
  return /^[A-Za-z_][A-Za-z0-9_.]*$/.test(name) ? name : `'${name.replace(/'/g, "''")}'`;
}

/** Runs one Calc change and redraws. Returns the answer, or null on error. */
async function change(cmd, args = {}) {
  const r = await callInOrder(cmd, args);
  if (r.kind === 'error') {
    toast(r.message, 'error');
    return null;
  }
  absorb(r);
  // A rename also rewrote the report in the same step.
  // In a plain 'state' answer, `document` is the open document's id.
  if (r.kind !== 'state' && r.document) setDocument(r.document, true);
  if (r.message) toast(r.message);
  await loadOverview();
  await loadGrid();
  emit('calc-changed', 'calc');
  return r;
}

// ------------------------------------------------------------ navigator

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

function navItem(label, meta, active, onclick, extra, color) {
  const el = h(
    'div',
    {
      class: `table-nav-item${active ? ' active' : ''}`,
      role: 'button',
      tabindex: '0',
      onclick,
      onkeydown: (e) => e.key === 'Enter' && onclick(),
    },
    h('div', { class: 'nav-item-text' }, h('strong', null, label), meta ? h('div', { class: 'tabular muted' }, meta) : null),
    extra,
  );
  if (color && HEX.test(color)) el.style.borderInlineStart = `4px solid ${color}`;
  return el;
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
        onclick: (e) => {
          e.stopPropagation();
          change('calc_set_sheet_hidden', { sheet: s.name, hidden: !s.hidden });
        },
      },
      s.hidden ? 'Show' : 'Hide',
    );
    const tables = ov.tables.filter((t) => t.sheet === s.name).map((t) => `${t.name} (${t.rows})`);
    const item = navItem(s.name, tables.join(' · ') || 'No tables', s.name === calc.sheet, () => selectSheet(s.name), toggle, s.color);
    item.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      sheetMenu(s.name, e.clientX, e.clientY);
    });
    return item;
  };
  fill($('nav-shown-tables'), ov.sheets.filter((s) => !s.hidden).map(sheetRow));
  fill($('nav-hidden-tables'), ov.sheets.filter((s) => s.hidden).map(sheetRow));
  const names = ov.names || [];
  fill(
    $('nav-names'),
    names.length
      ? names.map((n) => navItem(n.name, n.refers_to, false, () => goTo(n.name)))
      : h('div', { class: 'muted' }, 'Select cells and type a name in the name box.'),
  );
}

function sheetMenu(sheet, x, y) {
  popMenu(
    [
      ['Rename…', () => renameSheet(sheet)],
      ['Duplicate', () => change('calc_duplicate_sheet', { sheet })],
      ['Move up', () => change('calc_move_sheet', { sheet, by: -1 })],
      ['Move down', () => change('calc_move_sheet', { sheet, by: 1 })],
      ['Tab colour…', () => sheetColor(sheet)],
      ['Delete…', () => deleteSheet(sheet)],
    ],
    x,
    y,
    'Sheet',
  );
}

function selectSheet(name) {
  calc.sheet = name;
  calc.top = 1;
  calc.left = 1;
  calc.rows = PAGE_ROWS;
  calc.sel = null;
  calc.anchor = null;
  renderNavigator();
  loadGrid();
}

// ------------------------------------------------------------ grid

export async function loadGrid() {
  if (!calc.sheet) {
    fill($('calc-grid-container'), h('div', { class: 'empty-state' }, 'No sheets yet.'));
    return;
  }
  const want = { sheet: calc.sheet, top: calc.top, left: calc.left, rows: calc.rows, cols: PAGE_COLS };
  const r = await call('calc_cells', want);
  // A newer request (another sheet or place) may have started meanwhile,
  // for example opening a table while the workspace is still loading:
  // drop this older answer so it cannot draw over the newer one.
  if (want.sheet !== calc.sheet || want.top !== calc.top || want.left !== calc.left) return;
  if (r.kind !== 'calc_cells') {
    if (r.kind === 'error') toast(r.message, 'error');
    return;
  }
  calc.view = r;
  renderGrid();
  if (calc.sel) showSelection();
}

function inRange(row, col) {
  const r = selRange();
  return Boolean(r) && row >= r.top && row <= r.bottom && col >= r.left && col <= r.right;
}

function renderGrid() {
  const v = calc.view;
  const cols = h(
    'colgroup',
    null,
    h('col', { class: 'row-num-col' }),
    v.col_numbers.map((c, i) => {
      const col = h('col', { dataset: { col: c } });
      col.style.width = `${Math.round(v.widths[i] || 90)}px`;
      return col;
    }),
  );
  const head = h(
    'tr',
    null,
    h('th', { class: 'row-num' }, ''),
    v.col_numbers.map((c) =>
      h('th', { class: c <= v.frozen_columns ? 'frozen-col' : null, onmousedown: (e) => selectColumn(c, e.shiftKey) }, columnLetter(c)),
    ),
  );
  const spanAt = spansIn(v);
  const body = v.cells.map((row, r) => {
    const R = v.row_numbers[r];
    return h(
      'tr',
      { class: R <= v.frozen_rows ? 'frozen-row' : null },
      h('td', { class: 'row-num', onmousedown: (e) => selectRow(R, e.shiftKey) }, String(R)),
      row.map((cell, c) => {
        const span = spanAt(r, c);
        if (!span) return null; // under a merged cell
        const { row: R, col: C } = span;
        const t = tableAt(R, C);
        const cls = ['excel-cell-static'];
        if (cell.kind === 'number') cls.push('num');
        if (cell.kind === 'error') cls.push('cell-error');
        if (cell.formula) cls.push('excel-cell-formula');
        if (t && R === t.header_row) cls.push('cell-header');
        else if (t) cls.push('cell-in-table');
        if (C <= v.frozen_columns) cls.push('frozen-col');
        if (inRange(R, C)) cls.push('cell-selected');
        if (inCopied(R, C)) cls.push(calc.clip.cut ? 'cell-cut' : 'cell-copied');
        const td = h(
          'td',
          {
            class: cls.join(' '),
            dataset: { row: R, col: C },
            title: cell.formula || null,
            onmousedown: (e) => {
              if (e.button !== 0) return;
              if (calc.editing && calc.editing.row === R && calc.editing.col === C) return;
              if (pointTarget()) {
                // A formula is being typed: the click puts this cell's
                // address in it, as in Excel. Focus stays in the formula.
                e.preventDefault();
                pointAt(R, C, e.shiftKey);
                calc.dragging = 'point';
                return;
              }
              selectCell(R, C, e.shiftKey);
              calc.dragging = 'select';
              $('calc-grid-container').focus({ preventScroll: true });
            },
            ondblclick: () => openCell(R, C, Boolean(t && R !== t.header_row)),
          },
          cell.text,
        );
        applyLook(td, v.cells, r, c, span);
        return td;
      }),
    );
  });
  const table = h('table', { class: 'excel-grid', role: 'grid', 'aria-label': `Sheet ${calc.sheet}` }, cols, h('thead', null, head), h('tbody', null, body));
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
  stickPanes(table);
}

/** Frozen rows and columns stay put while the rest scrolls under them. */
function stickPanes(table) {
  const v = calc.view;
  if (!v.frozen_rows && !v.frozen_columns) return;
  let top = table.tHead.offsetHeight;
  for (const tr of table.tBodies[0].rows) {
    if (!tr.classList.contains('frozen-row')) break;
    for (const td of tr.cells) td.style.top = `${top}px`;
    top += tr.offsetHeight;
  }
  const lefts = [];
  let left = 0;
  for (const cell of table.tHead.rows[0].cells) {
    lefts.push(left);
    left += cell.offsetWidth;
  }
  for (const tr of [...table.tHead.rows, ...table.tBodies[0].rows]) {
    [...tr.cells].forEach((cell, i) => {
      if (i === 0 || cell.classList.contains('frozen-col')) {
        if (i === 0 && !v.frozen_columns) return;
        // Cells under a merged one aren't there, so count by column.
        const place = cell.dataset.col ? v.col_numbers.indexOf(Number(cell.dataset.col)) + 1 : i;
        cell.style.left = `${lefts[place]}px`;
        if (i === 0) cell.classList.add('frozen-col');
      }
    });
  }
}

function page(dr, dc) {
  calc.top = Math.max(1, calc.top + dr);
  calc.left = Math.max(1, calc.left + dc);
  loadGrid();
}

function cellAt(row, col) {
  const v = calc.view;
  if (!v) return null;
  // A merged cell whose first cell is scrolled away shows further on.
  const m = mergeAt(row, col);
  const seen = (list, n, last) => (m && !list.includes(n) ? list.findIndex((x) => x > n && x <= last) : list.indexOf(n));
  const r = seen(v.row_numbers, row, m?.bottom);
  const c = seen(v.col_numbers, col, m?.right);
  return r >= 0 && c >= 0 ? v.cells[r][c] : null;
}

function editText(cell) {
  return cell ? cell.formula || (cell.kind === 'empty' ? '' : cell.text) : '';
}

// ------------------------------------------------------------ pointing

// After one of these, a click on a cell adds its address to the formula.
const POINT_AFTER = /[=+\-*/^(,:;&<>]$/;

/** The input a click would add a cell address to, or null. */
function pointTarget() {
  const bar = $('calc-formula-display');
  const input = calc.editing ? calc.editing.input : document.activeElement === bar && calc.sel ? bar : null;
  if (!input || !input.value.startsWith('=')) return null;
  const caret = input.selectionStart ?? input.value.length;
  const p = calc.point;
  // Clicking again replaces the address the last click put in.
  if (p && p.input === input && p.end === caret && input.selectionEnd === caret) return input;
  if (POINT_AFTER.test(input.value.slice(0, caret))) {
    calc.point = { input, start: caret, end: input.selectionEnd ?? caret, from: null };
    return input;
  }
  return null;
}

function pointAt(row, col, extend) {
  const p = calc.point;
  if (!p) return;
  if (!extend || !p.from) p.from = { row, col };
  const r = {
    top: Math.min(p.from.row, row),
    left: Math.min(p.from.col, col),
    bottom: Math.max(p.from.row, row),
    right: Math.max(p.from.col, col),
  };
  const ref = rangeText(r);
  const v = p.input.value;
  p.input.value = v.slice(0, p.start) + ref + v.slice(p.end);
  p.end = p.start + ref.length;
  p.input.setSelectionRange(p.end, p.end);
  const bar = $('calc-formula-display');
  if (p.input !== bar) bar.value = p.input.value;
  markPointed(r);
}

function markPointed(r) {
  for (const td of document.querySelectorAll('#calc-grid-container td[data-row]')) {
    const R = Number(td.dataset.row);
    const C = Number(td.dataset.col);
    td.classList.toggle('cell-pointed', Boolean(r) && R >= r.top && R <= r.bottom && C >= r.left && C <= r.right);
  }
}

function stopPointing() {
  calc.point = null;
  markPointed(null);
}

/** Mouse moves with the button down: grow the selection or the address. */
function dragOver(e) {
  if (!calc.dragging) return;
  if (!(e.buttons & 1)) {
    calc.dragging = null;
    return;
  }
  const td = e.target.closest && e.target.closest('td[data-row]');
  if (!td) return;
  const row = Number(td.dataset.row);
  const col = Number(td.dataset.col);
  if (calc.dragging === 'point') {
    pointAt(row, col, true);
    return;
  }
  if (!calc.sel || (calc.sel.row === row && calc.sel.col === col)) return;
  if (!calc.anchor) calc.anchor = calc.sel;
  calc.sel = { row, col };
  showSelection();
}

function showSelection() {
  const r = selRange();
  const box = $('calc-cell-ref');
  if (document.activeElement !== box) box.value = r ? rangeText(r) : '';
  const cell = calc.sel ? cellAt(calc.sel.row, calc.sel.col) : null;
  $('calc-formula-display').value = editText(cell);
  for (const td of document.querySelectorAll('#calc-grid-container td[data-row]')) {
    td.classList.toggle('cell-selected', inRange(Number(td.dataset.row), Number(td.dataset.col)));
  }
  const t = calc.sel ? tableAt(calc.sel.row, calc.sel.col) : null;
  if (t !== calc.table) {
    calc.table = t;
    renderImpact();
  }
}

function selectCell(row, col, extend) {
  if (extend && calc.sel) {
    if (!calc.anchor) calc.anchor = calc.sel;
  } else calc.anchor = null;
  calc.sel = extend ? { row, col } : firstOf(row, col);
  showSelection();
}

function selectRow(row, extend) {
  if (!extend || !calc.sel) calc.anchor = { row, col: 1 };
  calc.sel = { row, col: 16384 };
  showSelection();
}

function selectColumn(col, extend) {
  if (!extend || !calc.sel) calc.anchor = { row: 1, col };
  calc.sel = { row: 1048576, col };
  showSelection();
}

/** Moves the selection, scrolling the window when it leaves the screen. */
async function move(dr, dc, extend) {
  if (!calc.sel) {
    selectCell(calc.top, calc.left, false);
    return;
  }
  const v = calc.view;
  const step = (list, at, d, max) => {
    const i = list.indexOf(at);
    if (i >= 0 && list[i + d] !== undefined) return list[i + d];
    return Math.min(max, Math.max(1, at + d));
  };
  // Out of a merged cell, the way starts at its far side.
  const m = mergeAt(calc.sel.row, calc.sel.col);
  const from = m ? { row: dr > 0 ? m.bottom : m.top, col: dc > 0 ? m.right : m.left } : calc.sel;
  let row = dr ? step(v.row_numbers, from.row, dr, 1048576) : calc.sel.row;
  let col = dc ? step(v.col_numbers, from.col, dc, 16384) : calc.sel.col;
  if (!extend) ({ row, col } = firstOf(row, col));
  if (extend) {
    if (!calc.anchor) calc.anchor = calc.sel;
  } else calc.anchor = null;
  calc.sel = { row, col };
  const lastRow = v.row_numbers[v.row_numbers.length - 1];
  const lastCol = v.col_numbers[v.col_numbers.length - 1];
  const firstRow = v.row_numbers[v.frozen_rows] ?? v.row_numbers[0];
  const firstCol = v.col_numbers[v.frozen_columns] ?? v.col_numbers[0];
  let reload = false;
  if (row > lastRow) {
    calc.top += row - lastRow;
    reload = true;
  } else if (row < firstRow && row > v.frozen_rows) {
    calc.top = row;
    reload = true;
  }
  if (col > lastCol) {
    calc.left += col - lastCol;
    reload = true;
  } else if (col < firstCol && col > v.frozen_columns) {
    calc.left = col;
    reload = true;
  }
  if (reload) await loadGrid();
  else showSelection();
}

// ------------------------------------------------------------ typing

/** A double-click on a cell: on a figure of a pivot table, the rows behind
 * it, as in Excel (F2 or typing still edits it); else the cell is edited.
 * `inTable`: it is one of a table's rows. */
async function openCell(row, col, inTable) {
  if (calc.editing && calc.editing.row === row && calc.editing.col === col) return;
  const figure = inTable ? await pivotFigureAt(calc.sheet, row, col) : null;
  if (figure) showRowsBehind(figure);
  else editCell(row, col);
}

function editCell(row, col, first) {
  const td = document.querySelector(`#calc-grid-container td[data-row="${row}"][data-col="${col}"]`);
  if (!td) return;
  selectCell(row, col, false);
  const input = h('input', { class: 'excel-cell-input', type: 'text', 'aria-label': `Cell ${columnLetter(col)}${row}` });
  input.value = first !== undefined ? first : editText(cellAt(row, col));
  td.replaceChildren(input);
  attachFormulaHelp(input);
  input.focus();
  if (first === undefined) input.select();
  calc.editing = { row, col, input };
  let done = false;
  const finish = async (commit, dr, dc) => {
    if (done) return;
    done = true;
    calc.editing = null;
    hideFormulaHelp();
    stopPointing();
    if (commit) await setCell(row, col, input.value);
    else renderGrid();
    $('calc-grid-container').focus({ preventScroll: true });
    if (dr || dc) await move(dr, dc, false);
  };
  input.addEventListener('keydown', (e) => {
    e.stopPropagation();
    if (e.key === 'Enter') {
      e.preventDefault();
      finish(true, e.shiftKey ? -1 : 1, 0);
    } else if (e.key === 'Tab') {
      e.preventDefault();
      finish(true, 0, e.shiftKey ? -1 : 1);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      finish(false);
    } else if (e.key === 'F3' && e.shiftKey) {
      e.preventDefault();
      insertFunctionDialog();
    }
  });
  input.addEventListener('input', () => {
    $('calc-formula-display').value = input.value;
    if (calc.point) markPointed(null);
  });
  input.addEventListener('blur', () => {
    // A click on a cell while picking keeps focus here; anything else ends it.
    if (calc.dragging === 'point') {
      input.focus();
      return;
    }
    if (calc.holdEdit) return;
    finish(true);
  });
}

async function setCell(row, col, input) {
  const before = cellAt(row, col);
  if (before && editText(before) === input) {
    renderGrid();
    return;
  }
  const r = await callInOrder('calc_set_cell', { sheet: calc.sheet, row, col, input });
  if (r.kind === 'error') {
    toast(r.message, 'error');
    renderGrid();
    return;
  }
  absorb(r);
  await loadOverview();
  await loadGrid();
  emit('calc-changed', 'calc');
}

/** Tab-separated text for the selected cells on screen, as Excel copies
 * them; the whole range's text comes from Rust a moment later (holdCopy). */
function selectionText() {
  const r = selRange();
  if (!r) return '';
  const lines = [];
  for (const R of calc.view.row_numbers) {
    if (R < r.top || R > r.bottom) continue;
    const line = [];
    for (const C of calc.view.col_numbers) {
      if (C < r.left || C > r.right) continue;
      const cell = cellAt(R, C);
      line.push(cell ? cell.text : '');
    }
    lines.push(line.join('\t'));
  }
  return lines.join('\r\n');
}

async function pasteText(text) {
  if (!calc.sel || !text) return;
  const rows = text.replace(/\r\n?/g, '\n').replace(/\n$/, '').split('\n').map((l) => l.split('\t'));
  const count = rows.reduce((n, r) => n + r.length, 0);
  if (count > MAX_PASTE) {
    toast(`That is ${count.toLocaleString()} cells; one paste takes up to 10,000.`, 'error');
    return;
  }
  const r = selRange();
  await change('calc_set_cells', { sheet: calc.sheet, top: r.top, left: r.left, rows });
}

// ------------------------------------------------------------ copy and paste
//
// Phase 11 part 1. A copy or cut keeps the cells (formulas as written,
// values, formatting) in Rust for calc_paste; the system clipboard gets the
// shown text for other apps. Ctrl+V pastes the held cells when the
// clipboard still has their text, and plain text otherwise.

function inCopied(row, col) {
  const c = calc.clip;
  if (!c || c.sheet !== calc.sheet) return false;
  const r = c.range;
  return row >= r.top && row <= r.bottom && col >= r.left && col <= r.right;
}

function markCopied() {
  for (const td of document.querySelectorAll('#calc-grid-container td[data-row]')) {
    const on = inCopied(Number(td.dataset.row), Number(td.dataset.col));
    td.classList.toggle('cell-copied', on && !calc.clip.cut);
    td.classList.toggle('cell-cut', on && calc.clip.cut);
  }
}

/** Drops the held cells (Escape, a paste from elsewhere, a cut pasted). */
function forgetCopy() {
  if (!calc.clip) return;
  calc.clip = null;
  markCopied();
}

/** Line breaks and a last line break vary between apps. */
function sameText(a, b) {
  const norm = (t) => String(t).replace(/\r\n?/g, '\n').replace(/\n$/, '');
  return norm(a) === norm(b);
}

function copyCells(e, cut) {
  if (calc.editing || !calc.sel) return;
  e.preventDefault();
  // The text on screen at once, in case the full text can't be written.
  e.clipboardData.setData('text/plain', selectionText());
  holdCopy(cut);
}

async function holdCopy(cut) {
  const r = await call('calc_copy', { sheet: calc.sheet, range: selRange(), cut });
  if (r.kind === 'error') {
    toast(r.message, 'error');
    return;
  }
  calc.clip = { text: r.text, sheet: r.sheet, range: r.range, cut: r.cut };
  markCopied();
  try {
    await navigator.clipboard.writeText(r.text);
  } catch {
    // The on-screen text from the copy event stays on the clipboard.
  }
}

function onPaste(e) {
  if (calc.editing || !calc.sel) return;
  e.preventDefault();
  const text = e.clipboardData.getData('text/plain');
  if (calc.clip && sameText(text, calc.clip.text)) {
    pasteCopied('all', false);
    return;
  }
  forgetCopy();
  pasteText(text);
}

const NOTHING_COPIED = 'Copy cells in Calc first (Ctrl+C). Text from other apps pastes with Ctrl+V.';

/** Pastes the held cells at the selection. `mode`: all, formulas, values
 * or formats. */
async function pasteCopied(mode, transpose) {
  if (!needSel()) return;
  if (!calc.clip) {
    toast(NOTHING_COPIED);
    return;
  }
  const r = selRange();
  const cut = calc.clip.cut;
  const done = await change('calc_paste', { sheet: calc.sheet, top: r.top, left: r.left, mode, transpose });
  if (done && cut) forgetCopy();
}

/** The Paste menu: what to paste from the cells copied in Calc. */
function pasteMenu(x, y) {
  if (!needSel()) return;
  const c = calc.clip;
  if (!c) {
    toast(NOTHING_COPIED);
    return;
  }
  const whole = (run) => (c.cut ? null : run);
  const why = c.cut ? 'Cut cells paste as they are; copy them instead to paste part of them' : null;
  const from = `${c.cut ? 'Cut' : 'Copied'}: ${quoteSheet(c.sheet)}!${rangeText(c.range)}`;
  popMenu(
    [
      ['Paste', () => pasteCopied('all', false), `${from}. Formulas, values and formatting (Ctrl+V)`],
      ['Formulas', whole(() => pasteCopied('formulas', false)), why || 'Formulas and values; the formatting here stays'],
      ['Values only', whole(() => pasteCopied('values', false)), why || 'The results, without formulas or formatting'],
      ['Formatting only', whole(() => pasteCopied('formats', false)), why || 'The look only; what the cells hold stays'],
      null,
      ['Transpose', whole(() => pasteCopied('all', true)), why || 'Rows become columns and columns rows'],
    ],
    x,
    y,
    `Paste. ${from}`,
  );
}

/** Opens the Paste menu under a ribbon button, or under the selection. */
function pasteMenuAt(target) {
  const grid = $('calc-grid-container');
  const box = (target || grid.querySelector('td.cell-selected') || grid).getBoundingClientRect();
  pasteMenu(box.left, box.bottom + 2);
}

function gridKeys(e) {
  if (calc.editing || !calc.sheet) return;
  const mod = e.ctrlKey || e.metaKey;
  const k = e.key;
  const arrows = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] };
  if (arrows[k]) {
    e.preventDefault();
    const [dr, dc] = arrows[k];
    if (mod && calc.sel) {
      // Ctrl+arrow: to the first row or column, or the window's far edge.
      const v = calc.view;
      calc.anchor = e.shiftKey ? calc.anchor || calc.sel : null;
      if (dr) calc.sel = { row: dr < 0 ? 1 : v.row_numbers[v.row_numbers.length - 1], col: calc.sel.col };
      else calc.sel = { row: calc.sel.row, col: dc < 0 ? 1 : v.col_numbers[v.col_numbers.length - 1] };
      if (dr < 0) calc.top = 1;
      if (dc < 0) calc.left = 1;
      if (dr < 0 || dc < 0) loadGrid();
      else showSelection();
      return;
    }
    move(dr, dc, e.shiftKey);
  } else if (k === 'Enter') {
    e.preventDefault();
    move(e.shiftKey ? -1 : 1, 0, false);
  } else if (k === 'Tab') {
    e.preventDefault();
    move(0, e.shiftKey ? -1 : 1, false);
  } else if (k === 'F3' && e.shiftKey && calc.sel) {
    e.preventDefault();
    insertFunctionDialog();
  } else if (k === 'F2' && calc.sel) {
    e.preventDefault();
    editCell(calc.sel.row, calc.sel.col);
  } else if (k === 'Escape' && calc.clip) {
    e.preventDefault();
    forgetCopy();
  } else if (mod && e.altKey && k.toLowerCase() === 'v' && calc.sel) {
    // Ctrl+Alt+V: the Paste menu, as Excel's Paste Special.
    e.preventDefault();
    pasteMenuAt(null);
  } else if ((k === 'Delete' || k === 'Backspace') && calc.sel) {
    e.preventDefault();
    clearCells();
  } else if (mod && k.toLowerCase() === 'z') {
    e.preventDefault();
    if (e.shiftKey) calcRedo();
    else calcUndo();
  } else if (mod && k.toLowerCase() === 'y') {
    e.preventDefault();
    calcRedo();
  } else if (mod && k.toLowerCase() === 'b') {
    e.preventDefault();
    toggleLook('bold');
  } else if (mod && k.toLowerCase() === 'i') {
    e.preventDefault();
    toggleLook('italic');
  } else if (mod && k === 'Home') {
    e.preventDefault();
    calc.top = 1;
    calc.left = 1;
    calc.sel = { row: 1, col: 1 };
    calc.anchor = null;
    loadGrid();
  } else if (!mod && !e.altKey && k.length === 1 && calc.sel) {
    // Typing starts editing the selected cell with that character.
    e.preventDefault();
    editCell(calc.sel.row, calc.sel.col, k);
  }
}

// ------------------------------------------------------------ undo

/** Phase 10 part 1: one cell set from the pages (a table cell typed in
 * there), as if typed in the grid. The answer, or null on an error (shown). */
export async function setCellFromPages(sheet, row, col, input) {
  return change('calc_set_cell', { sheet, row, col, input });
}

/** Phase 10 part 2: a row or column added to or deleted from a table on
 * the pages (`edit`: 'row_above', 'row_below', 'delete_row',
 * 'column_left', 'column_right', 'delete_column'), from the cell at data
 * row `row` (0: the column names) and column `col` (0-based). One Calc undo
 * step. The answer, or null on an error (shown). */
export async function tableEditFromPages(table, edit, row, col) {
  return change('calc_table_edit', { table, edit, row, col });
}

/** Phase WP session 10: cells of a table on the pages merged or split. The
 * answer, or null on an error (shown). */
export async function mergeFromPages(sheet, range, how) {
  return change('calc_merge', { sheet, range, change: how });
}

export async function calcUndo() {
  await change('calc_undo');
}

export async function calcRedo() {
  await change('calc_redo');
}

// ------------------------------------------------------------ dialogs

/**
 * A small form. Fields are { id, label, type ('text' | 'number' |
 * 'checkbox'), value }. `done(values)` resolves true to close.
 */
export function dialog(title, intro, fields, okLabel, done, danger = false, closed = null) {
  const modal = $('modal-calc');
  const inputs = {};
  const rows = fields.map((f) => {
    let input;
    if (f.type === 'checkbox') {
      input = h('input', { id: `cd-${f.id}`, type: 'checkbox', checked: Boolean(f.value) });
    } else if (f.type === 'textarea') {
      input = h('textarea', { id: `cd-${f.id}`, rows: 5, spellcheck: 'false', placeholder: f.placeholder || '' });
      input.value = f.value ?? '';
    } else if (f.type === 'select') {
      input = h('select', { id: `cd-${f.id}` }, f.options.map(([value, label]) => h('option', { value }, label)));
      input.value = f.value;
    } else {
      input = h('input', { id: `cd-${f.id}`, type: f.type || 'text', min: f.min, max: f.max });
      input.value = f.value ?? '';
    }
    inputs[f.id] = input;
    return f.type === 'checkbox'
      ? h('label', { class: 'check-row' }, input, ' ', f.label)
      : h('label', { class: 'field' }, h('span', { class: 'panel-label' }, f.label), input);
  });
  const ok = h('button', { class: danger ? 'btn-danger' : 'btn-primary', type: 'button' }, okLabel);
  const cancel = h('button', { class: 'btn-subtle', type: 'button' }, 'Cancel');
  const close = () => {
    show(modal, false);
    modal.onkeydown = null;
    if (store.workspace === 'calc') $('calc-grid-container').focus({ preventScroll: true });
    if (closed) closed();
  };
  const submit = async () => {
    const values = {};
    for (const [id, el] of Object.entries(inputs)) {
      if (el.type === 'checkbox') values[id] = el.checked;
      else if (el.tagName === 'TEXTAREA') values[id] = el.value;
      else if (el.type === 'number') values[id] = Number(el.value);
      else values[id] = el.value.trim();
    }
    if (await done(values)) close();
  };
  ok.onclick = submit;
  cancel.onclick = close;
  fill(
    $('modal-calc-card'),
    h('div', { class: 'modal-header' }, h('strong', { id: 'modal-calc-title' }, title)),
    h('div', { class: 'modal-body' }, typeof intro === 'string' ? h('p', null, intro) : intro, rows),
    h('div', { class: 'modal-footer' }, fields.length || okLabel !== 'Close' ? cancel : null, ok),
  );
  modal.onkeydown = (e) => {
    if (e.key === 'Escape') close();
    else if (e.key === 'Enter' && e.target.tagName === 'INPUT') submit();
  };
  show(modal, true);
  const first = Object.values(inputs)[0];
  (first || ok).focus();
  if (first && first.select) first.select();
}

/** Where a sheet, table or name is used, as lines for a dialog. */
async function impactLines(type, name) {
  const r = await call('calc_impact', { target: { type, name } });
  if (r.kind !== 'impact') return [h('p', null, r.message || '')];
  const lines = [h('p', null, r.summary)];
  if (r.formula_cells.length) {
    const more = r.formula_cells.length > 8 ? '…' : '';
    lines.push(h('p', { class: 'muted' }, `Formulas: ${r.formula_cells.slice(0, 8).join(', ')}${more}`));
  }
  return lines;
}

// ------------------------------------------------------------ commands

function needSel() {
  if (!calc.sel) toast('Select some cells first.');
  return Boolean(calc.sel);
}

function needTable() {
  if (!calc.table) toast('Select a cell inside a table first.');
  return calc.table;
}

function newTable(blank) {
  if (!calc.sheet) return;
  const r = selRange() || { top: 1, left: 1, bottom: 1, right: 1 };
  const fields = [{ id: 'name', label: 'Table name', value: store.overview?.next_table_name || 'Table1' }];
  if (blank) {
    fields.push({ id: 'columns', label: 'Columns', type: 'number', value: 3, min: 1, max: 50 });
    fields.push({ id: 'rows', label: 'Rows', type: 'number', value: 5, min: 1, max: 1000 });
  } else {
    fields.push({ id: 'header', label: 'The first row holds the column names', type: 'checkbox', value: true });
  }
  const where = blank ? `starting at ${columnLetter(r.left)}${r.top}` : `from ${rangeText(r)}`;
  dialog(
    blank ? 'New blank table' : 'Make a table',
    `A table ${where}. The report can use it as soon as it exists. Names start with a letter and use letters, digits, _ or .`,
    fields,
    'Create',
    async (v) => {
      const args = { sheet: calc.sheet, range: r, name: v.name, header: Boolean(v.header) };
      if (blank) args.blank = { columns: v.columns, rows: v.rows };
      return Boolean(await change('calc_create_table', args));
    },
  );
}

async function renameTable() {
  const t = needTable();
  if (!t) return;
  const intro = await impactLines('table', t.name);
  intro.push(h('p', null, 'Every use in the report follows the new name. Undo puts both back.'));
  dialog('Rename table', intro, [{ id: 'name', label: 'New name', value: t.name }], 'Rename', async (v) =>
    Boolean(await change('calc_rename_table', { table: t.name, name: v.name })),
  );
}

async function deleteTable() {
  const t = needTable();
  if (!t) return;
  const intro = await impactLines('table', t.name);
  intro.push(h('p', null, 'Uses of it in the report show as broken until you fix them. Undo brings it back.'));
  dialog(
    `Delete ${t.name}`,
    intro,
    [{ id: 'keep', label: 'Keep the cell values on the sheet', type: 'checkbox', value: true }],
    'Delete',
    async (v) => Boolean(await change('calc_delete_table', { table: t.name, keep_cells: v.keep })),
    true,
  );
}

async function convertTable() {
  const t = needTable();
  if (!t) return;
  const intro = await impactLines('table', t.name);
  intro.push(h('p', null, 'The cells and formulas stay; the table name goes, so uses of it in the report break.'));
  dialog('Convert to a range', intro, [], 'Convert', async () => Boolean(await change('calc_convert_table', { table: t.name })));
}

function resizeTable() {
  const t = needTable();
  if (!t) return;
  dialog(
    `Resize ${t.name}`,
    `It has ${t.rows} data rows and ${t.columns.length} columns now.`,
    [
      { id: 'rows', label: 'Data rows', type: 'number', value: t.rows, min: 0 },
      { id: 'columns', label: 'Columns', type: 'number', value: t.columns.length, min: 1 },
    ],
    'Resize',
    async (v) => Boolean(await change('calc_resize_table', { table: t.name, rows: v.rows, columns: v.columns })),
  );
}

async function renameSheet(sheet = calc.sheet) {
  if (!sheet) return;
  const intro = await impactLines('sheet', sheet);
  dialog('Rename sheet', intro, [{ id: 'name', label: 'New name', value: sheet }], 'Rename', async (v) => {
    const wasCurrent = calc.sheet === sheet;
    const r = await change('calc_rename_sheet', { sheet, name: v.name });
    if (r && wasCurrent) selectSheet(v.name);
    return Boolean(r);
  });
}

async function deleteSheet(sheet = calc.sheet) {
  if (!sheet) return;
  const intro = await impactLines('sheet', sheet);
  intro.push(h('p', null, 'Tables on the sheet go with it. Undo brings it all back.'));
  dialog(`Delete ${sheet}`, intro, [], 'Delete sheet', async () => Boolean(await change('calc_delete_sheet', { sheet })), true);
}

/** Colour picker (theme, standard, recent and any other colour). `apply(colour or null)`. */
function colorDialog(title, current, noneLabel, apply) {
  const modal = $('modal-calc');
  const close = () => {
    show(modal, false);
    modal.onkeydown = null;
    $('calc-grid-container').focus({ preventScroll: true });
  };
  const used = (store.overview?.sheets || []).map((s) => s.color).filter(Boolean);
  const panel = colorPanel({
    current,
    used,
    noneLabel,
    pick: (c) => {
      close();
      apply(c && HEX.test(c) ? c.toUpperCase() : null);
    },
  });
  fill(
    $('modal-calc-card'),
    h('div', { class: 'modal-header' }, h('strong', { id: 'modal-calc-title' }, title)),
    h('div', { class: 'modal-body' }, panel),
    h('div', { class: 'modal-footer' }, h('button', { class: 'btn-subtle', type: 'button', onclick: close }, 'Cancel')),
  );
  modal.onkeydown = (e) => {
    if (e.key === 'Escape') close();
  };
  show(modal, true);
  (panel.querySelector('.swatch.active') || panel.querySelector('.swatch')).focus();
}

function sheetColor(sheet = calc.sheet) {
  if (!sheet) return;
  const current = store.overview.sheets.find((s) => s.name === sheet)?.color || '';
  colorDialog('Tab colour', current, 'No colour', (c) => change('calc_set_sheet_color', { sheet, color: c }));
}

function clearCells() {
  if (needSel()) change('calc_clear', { sheet: calc.sheet, range: selRange() });
}

function rowsOrColumns(kind, insert) {
  if (!needSel()) return;
  const r = selRange();
  const columns = kind === 'columns';
  const at = columns ? r.left : r.top;
  const count = columns ? r.right - r.left + 1 : r.bottom - r.top + 1;
  if (count > 10000) {
    toast('Select fewer rows or columns.', 'error');
    return;
  }
  change(`calc_${insert ? 'insert' : 'delete'}_${kind}`, { sheet: calc.sheet, at, count });
}

function setSize(columns) {
  if (!needSel()) return;
  const r = selRange();
  dialog(
    columns ? 'Column width' : 'Row height',
    columns ? 'Width in pixels, 10 to 800.' : 'Height in pixels, 8 to 400.',
    [{ id: 'size', label: columns ? 'Width' : 'Height', type: 'number', value: columns ? 90 : 20 }],
    'Set',
    async (v) =>
      Boolean(
        await change('calc_set_size', {
          sheet: calc.sheet,
          columns,
          from: columns ? r.left : r.top,
          to: columns ? r.right : r.bottom,
          size: v.size,
        }),
      ),
  );
}

function setHidden(columns, hidden) {
  if (!needSel()) return;
  const r = selRange();
  // Showing works on the rows or columns either side of the hidden ones.
  const from = columns ? r.left : r.top;
  const to = columns ? r.right : r.bottom;
  change('calc_set_hidden', { sheet: calc.sheet, columns, from, to, hidden });
}

function freeze(kind) {
  if (!calc.sheet) return;
  let rows = 0;
  let columns = 0;
  if (kind === 'row') rows = 1;
  else if (kind === 'column') columns = 1;
  else if (kind === 'here') {
    if (!needSel()) return;
    rows = calc.sel.row - 1;
    columns = calc.sel.col - 1;
  }
  change('calc_freeze', { sheet: calc.sheet, rows, columns });
}

function format(type, value) {
  if (needSel()) change('calc_format', { sheet: calc.sheet, range: selRange(), change: { type, value } });
}

function toggleLook(which) {
  if (!needSel()) return;
  const cell = cellAt(calc.sel.row, calc.sel.col);
  format(which, !(cell && cell.look && cell.look[which]));
}

function fillColor() {
  if (!needSel()) return;
  const cell = cellAt(calc.sel.row, calc.sel.col);
  colorDialog('Fill colour', cell?.look?.fill || '', 'No fill', (c) => format('fill', c));
}

function textColor() {
  if (!needSel()) return;
  const cell = cellAt(calc.sel.row, calc.sel.col);
  colorDialog('Text colour', cell?.look?.color || '', 'Automatic', (c) => format('text_color', c));
}

/** Top, middle or bottom; the one it has already is taken off. */
function vertical(to) {
  if (!needSel()) return;
  const cell = cellAt(calc.sel.row, calc.sel.col);
  format('vertical', cell?.look?.valign === to ? 'general' : to);
}

const MERGES = [
  ['center', 'Merge and centre', 'One cell of the selected ones, its text in the middle'],
  ['across', 'Merge across', 'One cell in each selected row'],
  ['merge', 'Merge cells', 'One cell of the selected ones'],
  null,
  ['unmerge', 'Unmerge cells', 'Split the merged cells in the selection again'],
];

/** The Merge menu, under its button. */
function mergeMenu(e) {
  if (!needSel()) return;
  const range = selRange();
  const box = e.currentTarget.getBoundingClientRect();
  const run = (how) => () => change('calc_merge', { sheet: calc.sheet, range, change: how });
  popMenu(MERGES.map((m) => m && [m[1], run(m[0]), m[2]]), box.left, box.bottom + 2, `Merge ${rangeText(range)}`);
}

/** The line last chosen in the Borders window. */
const pen = { style: 'thin', color: '' };

const BORDER_EDGES = [
  ['all', '⊞', 'All'],
  ['outside', '□', 'Outside'],
  ['inside', '┼', 'Inside'],
  ['top', '▔', 'Top'],
  ['bottom', '▁', 'Bottom'],
  ['left', '▏', 'Left'],
  ['right', '▕', 'Right'],
];

/** The Borders window: pick a line, then press the edges it goes on. It
 * stays open, so a total's thin line above and double line below take four
 * presses. */
function bordersDialog() {
  if (!needSel()) return;
  const modal = $('modal-calc');
  const close = () => {
    show(modal, false);
    modal.onkeydown = null;
    $('calc-grid-container').focus({ preventScroll: true });
  };
  const style = h('select', { id: 'border-style' }, LINE_NAMES.map(([value, name]) => h('option', { value, selected: value === pen.style }, name)));
  style.addEventListener('change', () => {
    pen.style = style.value;
  });
  const color = h('input', { id: 'border-color', type: 'color', value: pen.color || '#111827' });
  const own = h('input', { id: 'border-auto', type: 'checkbox', checked: !pen.color });
  const setColor = () => {
    pen.color = own.checked ? '' : color.value.toUpperCase();
  };
  color.addEventListener('input', () => {
    own.checked = false;
    setColor();
  });
  own.addEventListener('change', setColor);
  const edge = ([edges, icon, name]) =>
    h(
      'button',
      {
        class: 'btn-subtle',
        type: 'button',
        dataset: { edges },
        onclick: () => format('border', { edges, line: { style: pen.style, ...(pen.color ? { color: pen.color } : {}) } }),
      },
      `${icon} ${name}`,
    );
  fill(
    $('modal-calc-card'),
    h('div', { class: 'modal-header' }, h('strong', { id: 'modal-calc-title' }, 'Borders')),
    h(
      'div',
      { class: 'modal-body' },
      h('label', { for: 'border-style' }, 'Line'),
      style,
      h('label', { for: 'border-color' }, 'Colour'),
      h('div', { class: 'border-color-row' }, color, h('label', null, own, ' The text’s colour')),
      h('div', { class: 'panel-label' }, 'Put it on the selected cells'),
      h(
        'div',
        { class: 'border-edges', role: 'group', 'aria-label': 'Edges' },
        BORDER_EDGES.map(edge),
        h('button', { class: 'btn-subtle', type: 'button', dataset: { edges: 'none' }, onclick: () => format('border', { edges: 'all' }) }, '✕ No borders'),
      ),
      h('p', { class: 'columns-note' }, 'A table’s own light lines are set in the report: right-click the table on the pages.'),
    ),
    h('div', { class: 'modal-footer' }, h('button', { class: 'btn-primary', type: 'button', onclick: close }, 'Done')),
  );
  modal.onkeydown = (e) => {
    if (e.key === 'Escape') close();
  };
  show(modal, true);
  style.focus();
}

// ----- names

async function goTo(text) {
  const r = await call('calc_locate', { sheet: calc.sheet, text });
  if (r.kind !== 'location') {
    toast(r.message || `${text} is not a cell, table or name.`, 'error');
    return;
  }
  if (r.sheet !== calc.sheet) {
    calc.sheet = r.sheet;
    renderNavigator();
  }
  calc.top = Math.max(1, r.range.top - 2);
  calc.left = Math.max(1, r.range.left - 1);
  calc.anchor = { row: r.range.top, col: r.range.left };
  calc.sel = { row: r.range.bottom, col: r.range.right };
  await loadGrid();
  $('calc-grid-container').focus({ preventScroll: true });
}

/** Name box: goes to a cell, table or name; a new name names the selection. */
async function nameBoxEnter(text) {
  const t = text.trim();
  if (!t) return;
  const ov = store.overview;
  const lower = t.toLowerCase();
  const known = (ov.names || []).some((n) => n.name.toLowerCase() === lower) || ov.tables.some((x) => x.name.toLowerCase() === lower);
  const newName = /^[A-Za-z_][A-Za-z0-9_.]*$/.test(t) && !/^[A-Za-z]{1,3}[0-9]+$/.test(t) && !known;
  if (calc.sel && newName) {
    const r = await change('calc_define_name', { name: t, refers_to: `${quoteSheet(calc.sheet)}!${absolute(selRange())}` });
    if (r) toast(`Named ${t}. In the report, type = and ${t} to show its value.`);
    $('calc-grid-container').focus({ preventScroll: true });
    return;
  }
  await goTo(t);
}

function defineName() {
  if (!needSel()) return;
  const ref = `${quoteSheet(calc.sheet)}!${absolute(selRange())}`;
  dialog('Name these cells', `${ref}. In the report, type = and the name to show its value.`, [{ id: 'name', label: 'Name', value: '' }], 'Name', async (v) =>
    Boolean(await change('calc_define_name', { name: v.name, refers_to: ref })),
  );
}

function nameManager() {
  const names = store.overview?.names || [];
  const close = () => show($('modal-calc'), false);
  const list = names.length
    ? names.map((n) =>
        h(
          'div',
          { class: 'impact-item name-row' },
          h('strong', null, n.name),
          h('span', { class: 'muted mono' }, ` ${n.refers_to} `),
          h('button', { class: 'btn-subtle btn-xs', type: 'button', onclick: () => editName(n) }, 'Edit'),
          h('button', { class: 'btn-subtle btn-xs', type: 'button', onclick: () => deleteName(n) }, 'Delete'),
          h(
            'button',
            {
              class: 'btn-subtle btn-xs',
              type: 'button',
              onclick: () => {
                close();
                goTo(n.name);
              },
            },
            'Go to',
          ),
        ),
      )
    : [h('p', { class: 'muted' }, 'No named cells yet.')];
  dialog('Named cells', list, [], 'Close', async () => true);
}

async function editName(n) {
  const intro = await impactLines('name', n.name);
  dialog(
    `Change ${n.name}`,
    intro,
    [
      { id: 'name', label: 'Name', value: n.name },
      { id: 'refers', label: 'Refers to', value: n.refers_to },
    ],
    'Save',
    async (v) => Boolean(await change('calc_update_name', { name: n.name, new_name: v.name, refers_to: v.refers })),
  );
}

async function deleteName(n) {
  const intro = await impactLines('name', n.name);
  dialog(`Delete ${n.name}`, intro, [], 'Delete', async () => Boolean(await change('calc_delete_name', { name: n.name })), true);
}

async function unsupportedFunctions() {
  const r = await call('calc_unsupported');
  if (r.kind !== 'functions') return;
  const intro = r.names.length
    ? [h('p', null, 'This workbook uses these, but Calc cannot work them out; their cells show an error:'), h('p', { class: 'mono' }, r.names.join(', '))]
    : [h('p', null, 'Every function used in this workbook is supported.')];
  dialog('Unsupported functions', intro, [], 'Close', async () => true);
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
  const r = selRange();
  const t = calc.table;
  const from = Math.max(r.left, t.left_col);
  const to = Math.min(r.right, t.left_col + t.columns.length - 1);
  emit('new-chart', { table: t.name, columns: t.columns.slice(from - t.left_col, to - t.left_col + 1) });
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
    h('button', { class: 'btn-subtle', type: 'button', onclick: () => emit('insert-table', calc.table.name) }, 'Insert this table in the report'),
  );
}

// ------------------------------------------------------------ function library

/** The formula input being typed in, if any: a cell being edited or the formula bar. */
function formulaInput() {
  const bar = $('calc-formula-display');
  if (calc.editing) return calc.editing.input;
  return document.activeElement === bar && calc.sel ? bar : null;
}

/**
 * Puts NAME() into a formula with the caret between the brackets, as
 * Excel's function library does. With no formula being typed, the selected
 * cell starts a new one.
 */
function insertFunction(name, target = formulaInput(), args = '') {
  let input = target && target.isConnected ? target : null;
  if (!input) {
    if (!calc.sel) {
      toast('Select a cell first.');
      return;
    }
    editCell(calc.sel.row, calc.sel.col, '=');
    input = calc.editing && calc.editing.input;
    if (!input) return;
  }
  let v = input.value;
  let start = input.selectionStart ?? v.length;
  let end = input.selectionEnd ?? start;
  if (!v.startsWith('=')) {
    v = '=';
    start = 1;
    end = 1;
  }
  const lead = POINT_AFTER.test(v.slice(0, start)) ? '' : '+';
  const head = `${lead}${name}(${args}`;
  input.value = v.slice(0, start) + head + ')' + v.slice(end);
  input.focus();
  const caret = start + head.length;
  input.setSelectionRange(args ? start + lead.length + name.length + 1 : caret, caret);
  input.dispatchEvent(new Event('input', { bubbles: true }));
}

/** Σ: a SUM of the numbers just above the cell, or just left of it. */
function autoSum() {
  const target = formulaInput();
  if (target || !calc.sel) {
    insertFunction('SUM', target);
    return;
  }
  const { row, col } = calc.sel;
  const isNumber = (r, c) => cellAt(r, c)?.kind === 'number';
  let r = row - 1;
  while (r >= 1 && isNumber(r, col)) r -= 1;
  let range = '';
  if (r < row - 1) range = rangeText({ top: r + 1, left: col, bottom: row - 1, right: col });
  else {
    let c = col - 1;
    while (c >= 1 && isNumber(row, c)) c -= 1;
    if (c < col - 1) range = rangeText({ top: row, left: c + 1, bottom: row, right: col - 1 });
  }
  insertFunction('SUM', null, range);
}

let fxMenuClose = null;

function closeFunctionMenu() {
  if (fxMenuClose) fxMenuClose();
}

/** The drop-down list of one function group (or of the "More" groups). */
function functionMenu(group, button) {
  closeFunctionMenu();
  const target = formulaInput();
  const menu = h('div', { id: 'fx-menu', class: 'fx-menu', role: 'menu', 'aria-label': `${group} functions` });
  const keep = (e) => e.preventDefault();
  const onKey = (e) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      closeFunctionMenu();
      if (target) target.focus();
      return;
    }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    const items = [...menu.querySelectorAll('[role="menuitem"]')];
    if (!items.length) return;
    e.preventDefault();
    const at = items.indexOf(document.activeElement);
    const next = at < 0 ? 0 : (at + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length;
    items[next].focus();
  };
  const outside = (e) => {
    if (!menu.contains(e.target) && e.target !== button && !button.contains(e.target)) closeFunctionMenu();
  };
  const item = (label, title, run, cls = 'fx-item') =>
    h('button', { type: 'button', class: cls, role: 'menuitem', title, onmousedown: keep, onclick: run }, label);
  const fillMenu = (name) => {
    const back = MORE_GROUPS.includes(name) && group === 'More functions';
    menu.replaceChildren(
      back ? item(`← ${name}`, 'Back to all groups', () => fillMenu('More functions'), 'fx-item fx-back') : null,
      ...(name === 'More functions'
        ? MORE_GROUPS.map((g) => item(`${g} ›`, `${BY_GROUP.get(g).length} functions`, () => fillMenu(g), 'fx-item fx-sub'))
        : BY_GROUP.get(name).map((fn) =>
            item(fn.name, syntaxText(fn), () => {
              closeFunctionMenu();
              insertFunction(fn.name, target);
            }),
          )),
    );
    menu.setAttribute('aria-label', `${name} functions`);
    if (!target) menu.querySelector('[role="menuitem"]')?.focus();
  };
  document.body.appendChild(menu);
  fillMenu(group);
  placeNear(menu, button.getBoundingClientRect());
  button.setAttribute('aria-expanded', 'true');
  document.addEventListener('mousedown', outside, true);
  document.addEventListener('keydown', onKey, true);
  fxMenuClose = () => {
    fxMenuClose = null;
    document.removeEventListener('mousedown', outside, true);
    document.removeEventListener('keydown', onKey, true);
    button.setAttribute('aria-expanded', 'false');
    menu.remove();
  };
}

/** fx: search every function by name or group, see its syntax, put it in. */
function insertFunctionDialog() {
  closeFunctionMenu();
  const target = formulaInput();
  const modal = $('modal-calc');
  const search = h('input', { id: 'fx-search', type: 'search', 'aria-label': 'Search for a function', placeholder: 'Search, e.g. LOOKUP' });
  const groups = h(
    'select',
    { id: 'fx-group', 'aria-label': 'Function group' },
    h('option', { value: '' }, 'All'),
    [...MAIN_GROUPS, ...MORE_GROUPS].map((g) => h('option', { value: g }, g)),
  );
  const list = h('select', { id: 'fx-list', size: 10, 'aria-label': 'Functions' });
  const syntax = h('p', { id: 'fx-syntax', class: 'mono fx-dialog-syntax', 'aria-live': 'polite' });
  const showSyntax = () => {
    const fn = FUNCTIONS.get(list.value);
    syntax.textContent = fn ? `${syntaxText(fn)} · ${fn.group}` : '';
  };
  const refill = () => {
    const q = search.value.trim().toUpperCase();
    const names = [...FUNCTIONS.values()]
      .filter((fn) => (!groups.value || fn.group === groups.value) && (!q || fn.name.includes(q)))
      .sort((a, b) => (q ? Number(!a.name.startsWith(q)) - Number(!b.name.startsWith(q)) : 0) || a.name.localeCompare(b.name));
    list.replaceChildren(...names.map((fn) => h('option', { value: fn.name }, fn.name)));
    if (names.length) list.selectedIndex = 0;
    showSyntax();
  };
  search.addEventListener('input', refill);
  groups.addEventListener('change', refill);
  list.addEventListener('change', showSyntax);
  calc.holdEdit = Boolean(calc.editing);
  const close = (name) => {
    show(modal, false);
    modal.onkeydown = null;
    calc.holdEdit = false;
    if (name) insertFunction(name, target);
    else if (target && target.isConnected) target.focus();
    else $('calc-grid-container').focus({ preventScroll: true });
  };
  const ok = h('button', { id: 'fx-insert', class: 'btn-primary', type: 'button', onclick: () => list.value && close(list.value) }, 'Insert');
  const cancel = h('button', { class: 'btn-subtle', type: 'button', onclick: () => close(null) }, 'Cancel');
  list.addEventListener('dblclick', () => list.value && close(list.value));
  fill(
    $('modal-calc-card'),
    h('div', { class: 'modal-header' }, h('strong', { id: 'modal-calc-title' }, 'Insert function')),
    h('div', { class: 'modal-body fx-dialog' }, h('div', { class: 'fx-dialog-find' }, search, groups), list, syntax),
    h('div', { class: 'modal-footer' }, cancel, ok),
  );
  modal.onkeydown = (e) => {
    if (e.key === 'Escape') close(null);
    else if (e.key === 'Enter' && list.value) {
      e.preventDefault();
      close(list.value);
    } else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && e.target === search) {
      e.preventDefault();
      list.focus();
    }
  };
  refill();
  show(modal, true);
  search.focus();
}

/** Commands for the ribbon. */
export const calcCommands = {
  undo: calcUndo,
  redo: calcRedo,
  clear: clearCells,
  paste: (e) => pasteMenuAt(e && e.currentTarget),
  bold: () => toggleLook('bold'),
  italic: () => toggleLook('italic'),
  fill: fillColor,
  noFill: () => format('fill', null),
  align: (a) => () => format('align', a),
  textColor,
  borders: bordersDialog,
  merge: mergeMenu,
  vertical: (v) => () => vertical(v),
  numberFormat: (preset) => () => format('number_format', preset),
  decimals: (by) => () => format('decimals', by),
  newTable: () => newTable(false),
  blankTable: () => newTable(true),
  renameTable,
  resizeTable,
  convertTable,
  deleteTable,
  insertRows: () => rowsOrColumns('rows', true),
  deleteRows: () => rowsOrColumns('rows', false),
  insertColumns: () => rowsOrColumns('columns', true),
  insertFunction: () => insertFunctionDialog(),
  autoSum,
  functionMenu: (group) => (e) => functionMenu(group, e.currentTarget),
  deleteColumns: () => rowsOrColumns('columns', false),
  columnWidth: () => setSize(true),
  rowHeight: () => setSize(false),
  hideRows: () => setHidden(false, true),
  showRows: () => setHidden(false, false),
  hideColumns: () => setHidden(true, true),
  showColumns: () => setHidden(true, false),
  freezeRow: () => freeze('row'),
  freezeColumn: () => freeze('column'),
  freezeHere: () => freeze('here'),
  unfreeze: () => freeze('none'),
  renameSheet: () => renameSheet(),
  duplicateSheet: () => calc.sheet && change('calc_duplicate_sheet', { sheet: calc.sheet }),
  moveSheetUp: () => calc.sheet && change('calc_move_sheet', { sheet: calc.sheet, by: -1 }),
  moveSheetDown: () => calc.sheet && change('calc_move_sheet', { sheet: calc.sheet, by: 1 }),
  sheetColor: () => sheetColor(),
  deleteSheet: () => deleteSheet(),
  defineName,
  nameManager,
  unsupported: unsupportedFunctions,
  chart: chartFromSelection,
  newSheet: addSheet,
  goToNameBox: () => $('calc-cell-ref').focus(),
};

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
  on('calc-changed', (from) => {
    // Calc's own edits have already redrawn the grid.
    if (from !== 'calc' && store.workspace === 'calc') loadOverview().then(loadGrid);
  });
  on('open-table', async (what) => {
    // From a document table block: { name, back } (the block to go back to).
    const name = typeof what === 'object' && what ? what.name : what;
    calc.back = typeof what === 'object' && what ? what.back : null;
    show($('btn-calc-back'), Boolean(calc.back));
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
  $('btn-calc-back').addEventListener('click', () => {
    const back = calc.back;
    calc.back = null;
    show($('btn-calc-back'), false);
    emit('show-workspace', 'document');
    if (back) emit('go-to-block', back);
  });
  on('document-loaded', () => {
    calc.back = null;
    show($('btn-calc-back'), false);
  });
  const grid = $('calc-grid-container');
  grid.setAttribute('tabindex', '0');
  grid.addEventListener('keydown', gridKeys);
  grid.addEventListener('mouseover', dragOver);
  document.addEventListener('mouseup', () => {
    calc.dragging = null;
  });
  grid.addEventListener('copy', (e) => copyCells(e, false));
  grid.addEventListener('cut', (e) => copyCells(e, true));
  grid.addEventListener('paste', onPaste);
  on('document-loaded', () => {
    calc.clip = null;
  });
  const box = $('calc-cell-ref');
  box.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      nameBoxEnter(box.value);
    } else if (e.key === 'Escape') {
      showSelection();
      grid.focus({ preventScroll: true });
    }
  });
  box.addEventListener('focus', () => box.select());
  const bar = $('calc-formula-display');
  attachFormulaHelp(bar);
  bar.addEventListener('input', () => {
    if (calc.point) markPointed(null);
  });
  bar.addEventListener('blur', () => {
    if (calc.dragging === 'point') bar.focus();
    else if (calc.point && calc.point.input === bar) stopPointing();
  });
  bar.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && calc.sel) {
      e.preventDefault();
      hideFormulaHelp();
      stopPointing();
      setCell(calc.sel.row, calc.sel.col, e.target.value).then(() => grid.focus({ preventScroll: true }));
    } else if (e.key === 'F3' && e.shiftKey && calc.sel) {
      e.preventDefault();
      insertFunctionDialog();
    } else if (e.key === 'Escape') {
      hideFormulaHelp();
      stopPointing();
      showSelection();
      grid.focus({ preventScroll: true });
    }
  });
  $('btn-chart-from-selection').addEventListener('click', chartFromSelection);
  show(grid, true);
}

export { calc };
