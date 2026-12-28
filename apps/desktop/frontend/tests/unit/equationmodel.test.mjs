import test from 'node:test';
import assert from 'node:assert/strict';
import { boxesNote, emptyBoxes, matrixLatex, nextStop, putIn, SEARCHED, TOOLS, withBoxes } from '../../src/equationmodel.js';

/** Puts `put` into `marked`, where `|` is the cursor or `|…|` what is
 * selected, and answers in the same way. */
function press(marked, put) {
  const [a, chosen, rest] = marked.split('|');
  const latex = marked.replaceAll('|', '');
  const end = rest === undefined ? a.length : a.length + chosen.length;
  const c = putIn(latex, a.length, end, put);
  const out = latex.slice(0, c.start) + c.text + latex.slice(c.end);
  return `${out.slice(0, c.caret)}|${out.slice(c.caret)}`;
}

const pieces = Object.fromEntries(TOOLS.flatMap((t) => (t.piece ? [t.piece] : (t.groups || []).flatMap(([, list]) => list))).map(([id, , , latex]) => [id, latex]));

test('a piece goes in with the cursor in its first empty box', () => {
  assert.equal(press('|', pieces.fraction), '\\frac{|}{}');
  assert.equal(press('a + |', pieces.sum), 'a + \\sum_{|}^{}{}');
  assert.equal(press('|', pieces['nth-root']), '\\sqrt[|]{}');
  assert.equal(press('|', pieces.words), '\\text{|}');
  assert.equal(press('2|', pieces.alpha), '2\\alpha |');
  assert.equal(press('|', matrixLatex(2, 2, 'pmatrix')), '\\begin{pmatrix} {|} & {} \\\\ {} & {} \\end{pmatrix}');
});

test('what is selected goes into the first box', () => {
  assert.equal(press('|a+b|=c', pieces.fraction), '\\frac{a+b}{|}=c');
  assert.equal(press('|a+b|', pieces.round), '\\left( {a+b} \\right)|');
  assert.equal(press('|ab|', pieces.power), '{ab}^{|}');
  assert.equal(press('|{{Loans[Rate]}}|', pieces.fraction), '\\frac{ {{Loans[Rate]}}}{|}');
});

test('a power goes on what is before the cursor, where that can have one', () => {
  assert.equal(press('x |', pieces.power), 'x^{|}');
  assert.equal(press('\\alpha |', pieces.index), '\\alpha_{|}');
  assert.equal(press('\\left( x \\right)|', pieces.power), '\\left( x \\right)^{|}');
  assert.equal(press('a + |', pieces.power), 'a + {|}^{}');
  assert.equal(press('a \\times |', pieces.power), 'a \\times {|}^{}');
});

test('a box in a box never looks like a live value', () => {
  assert.equal(press('\\frac{|}{}', pieces.power), '\\frac{ {|}^{}}{}');
});

test('empty boxes, and Tab from one to the next', () => {
  assert.deepEqual(emptyBoxes('\\frac{}{b}^{}'), [6, 12]);
  assert.deepEqual(emptyBoxes('\\sqrt[]{} x[] \\{\\} {{T[]}}'), [6, 8]);
  assert.equal(nextStop('\\frac{}{}', 6), 8);
  assert.equal(nextStop('\\frac{}{}', 8), 9, 'then behind it all');
  assert.equal(nextStop('\\frac{}{}', 9), null);
  assert.equal(nextStop('\\frac{}{}', 9, true), 8);
  assert.equal(nextStop('\\frac{}{}', 6, true), null);
  assert.equal(boxesNote('\\frac{a}{b}'), 'Looks good.');
  assert.match(boxesNote('\\frac{a}{}'), /^1 box is/);
  assert.match(boxesNote('\\frac{}{}'), /^2 boxes are/);
});

test('the drawing shows the empty boxes, and which one has the cursor', () => {
  assert.equal(withBoxes('\\frac{}{}', 8), '\\frac{□}{■}');
  assert.equal(withBoxes('a+b', 1), 'a+b');
});

test('the search starts with a piece or a button that is there', () => {
  for (const [name, , start] of SEARCHED) {
    if (typeof start === 'string') assert.ok(TOOLS.some((t) => t.id === start), name);
    else assert.ok(Object.values(pieces).includes(start[3]), name);
  }
});
