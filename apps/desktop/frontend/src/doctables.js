// New table from the document: a Calc table made on the "Document tables"
// sheet (blank, or from cells pasted from Excel), placed in the document at
// the cursor. Double-clicking the table block opens it in Tables & Calc.
import { call, callInOrder } from './ipc.js';
import { toast } from './dom.js';
import { on, emit, absorb, store } from './store.js';
import { editorCommands } from './editor.js';
import { dialog } from './calc.js';

/** Tab-separated text (as Excel copies it) → rows of cells. */
export function splitCells(text) {
  const lines = text.replace(/\r\n?/g, '\n').split('\n');
  while (lines.length && lines[lines.length - 1].trim() === '') lines.pop();
  return lines.map((l) => l.split('\t'));
}

async function newDocTable() {
  const ov = await call('calc_overview');
  if (ov.kind === 'calc_overview') store.overview = ov;
  const name = ov.kind === 'calc_overview' ? ov.next_table_name : 'Table1';
  dialog(
    'New table',
    'The table is kept in Tables & Calc on the "Document tables" sheet, so formulas, charts and Data Pills can use it. Give a size, or paste cells copied from Excel.',
    [
      { id: 'name', label: 'Table name (you can rename it later)', value: name },
      { id: 'columns', label: 'Columns', type: 'number', value: 3, min: 1, max: 50 },
      { id: 'rows', label: 'Rows', type: 'number', value: 5, min: 1, max: 1000 },
      { id: 'paste', label: 'Or paste cells (optional)', type: 'textarea', value: '', placeholder: 'Copy cells in Excel and paste them here' },
      { id: 'header', label: 'The first pasted row holds the column names', type: 'checkbox', value: true },
    ],
    'Create table',
    async (v) => {
      const args = { name: v.name };
      const cells = splitCells(v.paste || '');
      if (cells.length) {
        args.cells = cells;
        args.header = v.header;
      } else {
        args.columns = v.columns;
        args.rows = v.rows;
      }
      const r = await callInOrder('doc_new_table', args);
      if (r.kind !== 'doc_table') {
        toast(r.message || 'The table was not made.', 'error');
        return false;
      }
      absorb(r);
      emit('show-workspace', 'document');
      editorCommands.table(r.table);
      emit('calc-changed', 'document');
      toast(`Made table ${r.table}. Double-click it to edit it in Tables & Calc.`);
      return true;
    },
  );
}

export function initDocTables() {
  on('new-doc-table', newDocTable);
}
