// What the window with the rows behind a figure says; no page needed, unit
// tested.

/** The engine's types whose values are numbers. */
export const NUMBERS = /INT|DOUBLE|DECIMAL|FLOAT/i;

const counted = (n) => `${n.toLocaleString('en-US')} ${n === 1 ? 'row' : 'rows'}`;

/** "3 rows of Loans", or which of them are shown. */
export function rowsSaid({ table, offset, rows, total }) {
  if (!total) return `No rows of ${table} are behind this figure.`;
  const all = `${counted(total)} of ${table}`;
  if (rows.length >= total) return `${all}, to look at only.`;
  const [from, to] = [offset + 1, offset + rows.length].map((n) => n.toLocaleString('en-US'));
  return `${all}, to look at only. Rows ${from} to ${to} are shown; the figure counts all of them.`;
}
