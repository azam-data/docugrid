// The rows behind a figure of a pivot table (Phase 19): a window to look at,
// opened by a double-click on the figure, on the pages or in Calc. The work
// is the command `pivot_rows`, which scripts and agents use too.
import { call } from './ipc.js';
import { h, fill, toast } from './dom.js';
import { dialog } from './calc.js';
import { NUMBERS, rowsSaid } from './rowsbehindmodel.js';

/** Rows shown at once. */
const PAGE = 100;

/** The figure (`{ pivot, row, column }`) in a cell of Calc; null for a
 * label, a column name or a cell of anything else. */
export async function pivotFigureAt(sheet, row, col) {
  const r = await call('pivot_figure', { sheet, row, col });
  return r.kind === 'pivot_figure' ? r.figure : null;
}

/** Shows the rows behind `figure`; `after` runs when the window is closed. */
export async function showRowsBehind(figure, after = () => {}) {
  const first = await call('pivot_rows', { ...figure, limit: PAGE });
  if (first.kind !== 'pivot_rows') {
    toast(first.message || 'The rows behind this figure could not be read.', 'error');
    after();
    return;
  }
  const body = h('div', { class: 'rows-behind' });
  const load = async (table, offset) => {
    const r = await call('pivot_rows', { ...figure, table, offset, limit: PAGE });
    if (r.kind === 'pivot_rows') draw(r);
    else toast(r.message, 'error');
  };
  const draw = (r) => {
    const numbers = r.types.map((t) => NUMBERS.test(t));
    const pages = r.total > r.rows.length;
    fill(
      body,
      h('p', { class: 'rows-behind-figure' }, h('strong', null, r.figure), r.value === null ? ': empty' : `: ${r.value}`),
      (r.notes || []).map((n) => h('p', { class: 'muted' }, n)),
      r.tables.length > 1
        ? h(
            'div',
            { class: 'rows-behind-tables', role: 'group', 'aria-label': 'Rows of' },
            'Rows of ',
            r.tables.map((t) =>
              h('button', { class: `btn-subtle${t === r.table ? ' btn-active' : ''}`, type: 'button', 'aria-pressed': String(t === r.table), onclick: () => load(t, 0) }, t),
            ),
          )
        : null,
      h('p', { class: 'muted', role: 'status' }, rowsSaid(r)),
      r.rows.length
        ? h(
            'div',
            { class: 'rows-behind-grid', tabindex: '0' },
            h(
              'table',
              { class: 'excel-grid', 'aria-label': `Rows of ${r.table}` },
              h('thead', null, h('tr', null, r.columns.map((c) => h('th', null, c)))),
              h('tbody', null, r.rows.map((row) => h('tr', null, row.map((v, i) => h('td', { class: numbers[i] ? 'num' : null }, v ?? ''))))),
            ),
          )
        : null,
      pages
        ? h(
            'div',
            { class: 'grid-pager' },
            h('button', { class: 'btn-subtle', type: 'button', disabled: r.offset === 0, onclick: () => load(r.table, Math.max(0, r.offset - PAGE)) }, '← Previous'),
            h('button', { class: 'btn-subtle', type: 'button', disabled: r.offset + r.rows.length >= r.total, onclick: () => load(r.table, r.offset + PAGE) }, 'Next →'),
          )
        : null,
    );
  };
  draw(first);
  dialog(`Rows behind ${first.pivot}`, body, [], 'Close', () => true, false, after);
}
