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

/** The lines round the cell at `row`, `col` of `cells` (rows of
 * `{ look }`): its own and those of the cells beside it. */
export function edgesAt(cells, row, col) {
  const own = cells[row]?.[col]?.look?.borders;
  const beside = (r, c, side) => cells[r]?.[c]?.look?.borders?.[side];
  return {
    top: heavier(own?.top, beside(row - 1, col, 'bottom')),
    bottom: heavier(own?.bottom, beside(row + 1, col, 'top')),
    left: heavier(own?.left, beside(row, col - 1, 'right')),
    right: heavier(own?.right, beside(row, col + 1, 'left')),
  };
}

/** The CSS of one edge; a colour from a file is checked first. */
export function edgeCss(edge) {
  if (!edge || !Object.hasOwn(LINES, edge.style)) return '';
  return `${LINES[edge.style]} ${HEX.test(edge.color || '') ? edge.color : '#111827'}`;
}

/** Puts the look of the cell at `row`, `col` of `cells` on its element. */
export function applyLook(el, cells, row, col) {
  const look = cells[row][col].look || {};
  if (look.bold) el.style.fontWeight = '700';
  if (look.italic) el.style.fontStyle = 'italic';
  if (HEX.test(look.fill || '')) el.style.backgroundColor = look.fill;
  if (HEX.test(look.color || '')) el.style.color = look.color;
  if (['left', 'center', 'right'].includes(look.align)) el.style.textAlign = look.align;
  if (['top', 'middle', 'bottom'].includes(look.valign)) el.style.verticalAlign = look.valign;
  const edges = edgesAt(cells, row, col);
  for (const side of SIDES) if (edges[side]) el.style.setProperty(`border-${side}`, edgeCss(edges[side]));
  return el;
}
