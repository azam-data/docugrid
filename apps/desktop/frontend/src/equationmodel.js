// The equation box (Phase 13): what its buttons put in, and where its empty
// boxes are. Pure functions on the equation's LaTeX, so they can be tested
// without a page. An empty box is a `{}`, or the `[]` of `\sqrt[]{}`.

/** Signs that stand for an empty box in the drawing. */
const EMPTY = '□';
const CURRENT = '■';

/** What the buttons put in: `[id, face, name, latex]`. `#` in the LaTeX is
 * where the selected text goes, or an empty box. */
const FRACTION = ['fraction', 'a⁄b', 'Fraction', '\\frac{#}{}'];

const ROOTS = [
  ['root', '√', 'Square root', '\\sqrt{#}'],
  ['nth-root', 'ⁿ√', 'Other root', '\\sqrt[]{#}'],
];

const POWERS = [
  ['power', 'xⁿ', 'Power', '{#}^{}'],
  ['index', 'xₙ', 'Index', '{#}_{}'],
  ['power-index', 'xₙⁿ', 'Index and power', '{#}_{}^{}'],
];

const SUMS = [
  ['sum', '∑', 'Sum', '\\sum_{}^{}{#}'],
  ['product', '∏', 'Product', '\\prod_{}^{}{#}'],
  ['integral', '∫', 'Integral', '\\int_{}^{}{#}'],
];

const BRACKETS = [
  ['round', '( )', 'Round brackets', '\\left( {#} \\right)'],
  ['square', '[ ]', 'Square brackets', '\\left[ {#} \\right]'],
  ['curly', '{ }', 'Curly brackets', '\\left\\{ {#} \\right\\}'],
  ['absolute', '| |', 'Absolute value', '\\left| {#} \\right|'],
  ['cases', '{ ⋮', 'Two cases', '\\begin{cases} {#} & \\quad {} \\\\ {} & \\quad {} \\end{cases}'],
];

const WORDS = ['words', 'Aa', 'Words', '\\text{#}'];

const letters = (faces, names) => names.split(' ').map((name, i) => [name, [...faces][i], name, `\\${name} `]);

const SMALL = letters('αβγδεζηθικλμνξπρστυφχψω', 'alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi pi rho sigma tau upsilon phi chi psi omega');
const CAPITALS = letters('ΓΔΘΛΞΠΣΥΦΨΩ', 'Gamma Delta Theta Lambda Xi Pi Sigma Upsilon Phi Psi Omega');

const SIGNS = [
  ['times', '×', 'Times', '\\times '],
  ['divide', '÷', 'Divided by', '\\div '],
  ['plus-minus', '±', 'Plus or minus', '\\pm '],
  ['dot', '·', 'Dot', '\\cdot '],
  ['at-most', '≤', 'At most', '\\le '],
  ['at-least', '≥', 'At least', '\\ge '],
  ['not-equal', '≠', 'Not equal to', '\\ne '],
  ['about', '≈', 'About', '\\approx '],
  ['arrow', '→', 'Arrow', '\\to '],
  ['infinity', '∞', 'Infinity', '\\infty '],
  ['partial', '∂', 'Partial derivative', '\\partial '],
  ['in', '∈', 'In a set', '\\in '],
  ['percent', '%', 'Per cent', '\\% '],
  ['dots', '…', 'And so on', '\\ldots '],
];

/** The box's buttons: one with `piece` puts it in, one with `groups` shows
 * them, and the matrix button shows the sizes. */
export const TOOLS = [
  { id: 'fraction', face: 'a⁄b', name: 'Fraction', piece: FRACTION },
  { id: 'roots', face: '√', name: 'Root', groups: [['Roots', ROOTS]] },
  { id: 'powers', face: 'xⁿ', name: 'Power', groups: [['Powers and indices', POWERS]] },
  { id: 'sums', face: '∑', name: 'Sum', groups: [['Sums', SUMS]] },
  { id: 'brackets', face: '( )', name: 'Brackets', groups: [['Brackets', BRACKETS]] },
  { id: 'matrix', face: '[⋮⋮]', name: 'Matrix', sizes: true },
  { id: 'greek', face: 'αΩ', name: 'Greek', groups: [['Small letters', SMALL], ['Capital letters', CAPITALS]] },
  { id: 'signs', face: '≤', name: 'Signs', groups: [['Signs', SIGNS]] },
  { id: 'words', face: 'Aa', name: 'Words', piece: WORDS, tip: 'Words, in upright letters with their spaces' },
];

/** For the search for commands: `[name, other words, what it starts with]`,
 * a piece to put in or the id of a button above. */
export const SEARCHED = [
  ['Fraction', 'divide over division', FRACTION],
  ['Square root', 'radical', ROOTS[0]],
  ['Power', 'exponent squared', POWERS[0]],
  ['Sum', 'total sigma', SUMS[0]],
  ['Brackets', 'parentheses', 'brackets'],
  ['Matrix', 'determinant vector', 'matrix'],
  ['Greek letter', 'alpha beta sigma', 'greek'],
];

/** The most rows and columns the matrix button offers. */
export const MATRIX_MOST = 5;

/** The brackets round a matrix: `[LaTeX name, face, name]`. */
export const MATRIX_KINDS = [
  ['pmatrix', '( )', 'Round'],
  ['bmatrix', '[ ]', 'Square'],
  ['vmatrix', '| |', 'Determinant'],
  ['matrix', '—', 'None'],
];

/** The LaTeX of an empty matrix, to put in like the pieces above. */
export function matrixLatex(rows, columns, kind) {
  const row = (r) => Array.from({ length: columns }, (_, c) => (r + c ? '{}' : '{#}')).join(' & ');
  return `\\begin{${kind}} ${Array.from({ length: rows }, (_, r) => row(r)).join(' \\\\ ')} \\end{${kind}}`;
}

/** The empty boxes of `latex`: the place inside each. A live value
 * (`{{Table[Column]}}`) and an escaped bracket hold none. */
export function emptyBoxes(latex) {
  const out = [];
  let i = 0;
  while (i < latex.length) {
    if (latex.startsWith('{{', i) && latex.includes('}}', i)) i = latex.indexOf('}}', i) + 2;
    else if (latex.startsWith('\\sqrt[]', i)) {
      out.push(i + 6);
      i += 7;
    } else if (latex[i] === '\\') i += 2;
    else if (latex.startsWith('{}', i)) {
      out.push(i + 1);
      i += 2;
    } else i += 1;
  }
  return out;
}

/** `latex` as it is drawn: its empty boxes show, the one with the cursor
 * (at `caret`) filled. */
export function withBoxes(latex, caret) {
  let out = '';
  let from = 0;
  for (const at of emptyBoxes(latex)) {
    out += latex.slice(from, at) + (at === caret ? CURRENT : EMPTY);
    from = at;
  }
  return out + latex.slice(from);
}

/** Where Tab takes the cursor from `caret`: the next empty box, else the end
 * of the equation; with `back`, the empty box before. Null when there is
 * nowhere to go. */
export function nextStop(latex, caret, back = false) {
  const boxes = emptyBoxes(latex);
  if (back) return boxes.findLast((at) => at < caret) ?? null;
  return boxes.find((at) => at > caret) ?? (caret < latex.length ? latex.length : null);
}

/** Signs between two things, which take no power themselves. */
const BETWEEN = SIGNS.filter(([id]) => id !== 'infinity').map(([, , , latex]) => latex.trim());

/** Whether a power or an index put in after `latex` goes on what is there. */
function takesScript(latex) {
  return /[\p{L}\p{N})\]}]$/u.test(latex) && !BETWEEN.includes(/\\[a-z]+$/i.exec(latex)?.[0]);
}

/**
 * Puts a piece's LaTeX (`put`) in place of `latex` from `start` to `end`:
 * what is selected goes into its first box. Answers with what to type over
 * which part, and where the cursor goes: `{ start, end, text, caret }`.
 */
export function putIn(latex, start, end, put) {
  const chosen = latex.slice(start, end);
  let text = put;
  let from = start;
  const before = latex.slice(0, start).trimEnd();
  if (put.startsWith('{#}') && !chosen && takesScript(before)) {
    from = before.length;
    text = put.slice(3);
  }
  // `{{` begins a live value, so a box is kept off the bracket before it.
  const pad = (s, left) => (left.endsWith('{') && s.startsWith('{') ? ` ${s}` : s);
  const [head, tail] = text.split('#');
  if (tail !== undefined) text = head + pad(chosen, head) + tail;
  text = pad(text, latex.slice(0, from));
  // The first box that is still empty, else behind it all.
  const box = emptyBoxes(text)[0] ?? text.length;
  return { start: from, end, text, caret: from + box };
}

/** What the line under the equation says of its empty boxes. */
export function boxesNote(latex) {
  const n = emptyBoxes(latex).length;
  if (!n) return 'Looks good.';
  return n === 1 ? '1 box is still empty. Tab goes to it.' : `${n} boxes are still empty. Tab goes to the next one.`;
}
