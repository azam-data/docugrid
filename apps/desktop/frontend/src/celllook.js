// A table cell's look on screen, as set in Tables & Calc (Phase WP session 9):
// shared by the Calc grid and the classic editor's tables.
const HEX = /^#[0-9A-Fa-f]{6}$/;
const SIDES = ['top', 'bottom', 'left', 'right'];

/** The line styles of a cell's border, lightest first, as the PDF picks
 * between two cells (`CellLine::weight` in Rust), with how the screen draws
 * them: a grid line is 1px solid, so dashes and dots need 2px to show. */
const LINES = { dotted: '2px dotted', dashed: '2px dashed', thin: '1px solid', medium: '2px solid', double: '3px double', thick: '3px solid' };
const WEIGHT = Object.keys(LINES);

export const LINE_NAMES = [
  ['thin', 'Thin'],
  ['medium', 'Medium'],
  ['thick', 'Thick'],
  ['dashed', 'Dashed'],
  ['dotted', 'Dotted'],
  ['double', 'Double'],
];

const heavier = (a, b) => (!a || (b && WEIGHT.indexOf(b.style) > WEIGHT.indexOf(a.style)) ? b : a) || null;

/** Where the merged cells of a `calc_cells` answer fall in its window: a
 * function from a cell's place in it to `{ rows, cols, row, col }` (how many
 * of the window's rows and columns it takes, and the sheet row and column of
 * its first cell), or null for a cell under a merged one, not to be drawn. */
export function spansIn({ merges, row_numbers: rows, col_numbers: cols }) {
  const spans = new Map();
  const within = (list, from, to) => list.flatMap((n, i) => (n >= from && n <= to ? [i] : []));
  for (const m of merges || []) {
    const down = within(rows, m.top, m.bottom);
    const across = within(cols, m.left, m.right);
    for (const r of down) for (const c of across) spans.set(`${r},${c}`, null);
    if (down.length && across.length) spans.set(`${down[0]},${across[0]}`, { rows: down.length, cols: across.length, row: m.top, col: m.left });
  }
  return (r, c) => {
    const span = spans.get(`${r},${c}`);
    return span === undefined ? { rows: 1, cols: 1, row: rows[r], col: cols[c] } : span;
  };
}

/** The lines round the cell at `row`, `col` of `cells` (rows of
 * `{ look }`): its own and those of the cells beside it. A merged cell takes
 * `rows` and `cols` of them, and on each side the first line there. */
export function edgesAt(cells, row, col, { rows = 1, cols = 1 } = {}) {
  const line = (r, c, side) => cells[r]?.[c]?.look?.borders?.[side];
  const first = (count, pick) => Array.from({ length: count }, (_, i) => pick(i)).find(Boolean) || null;
  const bottom = row + rows - 1;
  const right = col + cols - 1;
  return {
    top: first(cols, (i) => heavier(line(row, col + i, 'top'), line(row - 1, col + i, 'bottom'))),
    bottom: first(cols, (i) => heavier(line(bottom, col + i, 'bottom'), line(bottom + 1, col + i, 'top'))),
    left: first(rows, (i) => heavier(line(row + i, col, 'left'), line(row + i, col - 1, 'right'))),
    right: first(rows, (i) => heavier(line(row + i, right, 'right'), line(row + i, right + 1, 'left'))),
  };
}

/** The CSS of one edge; a colour from a file is checked first. */
export function edgeCss(edge) {
  if (!edge || !Object.hasOwn(LINES, edge.style)) return '';
  return `${LINES[edge.style]} ${HEX.test(edge.color || '') ? edge.color : '#111827'}`;
}

/** Puts the look of the cell at `row`, `col` of `cells` on its element, and
 * its `span` when it is a merged one. */
export function applyLook(el, cells, row, col, span = {}) {
  if (span.rows > 1) el.rowSpan = span.rows;
  if (span.cols > 1) el.colSpan = span.cols;
  const look = cells[row][col].look || {};
  if (look.bold) el.style.fontWeight = '700';
  if (look.italic) el.style.fontStyle = 'italic';
  if (HEX.test(look.fill || '')) el.style.backgroundColor = look.fill;
  if (HEX.test(look.color || '')) el.style.color = look.color;
  if (['left', 'center', 'right'].includes(look.align)) el.style.textAlign = look.align;
  if (['top', 'middle', 'bottom'].includes(look.valign)) el.style.verticalAlign = look.valign;
  const edges = edgesAt(cells, row, col, span);
  for (const side of SIDES) if (edges[side]) el.style.setProperty(`border-${side}`, edgeCss(edges[side]));
  return el;
}
