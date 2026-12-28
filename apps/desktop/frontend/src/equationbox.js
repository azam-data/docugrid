// The box an equation is written in (Phase 13): buttons put in fractions,
// roots, matrices and so on, the equation is drawn as it will look in the
// report, and its LaTeX stands below, to type in as well. Tab goes from one
// empty box of the equation to the next.
import { $, fill, h, hideOnOutsideClick, placeNear, show, svgUrl, typeOver } from './dom.js';
import { call } from './ipc.js';
import { boxesNote, emptyBoxes, MATRIX_KINDS, MATRIX_MOST, matrixLatex, nextStop, putIn, TOOLS, withBoxes } from './equationmodel.js';

/** Wait this long after a key before drawing (ms). */
const DRAW_DELAY = 150;

/** `asked`: the LaTeX drawn last, with its boxes; `busy`: a drawing is on
 * its way; `run`: goes up with every opening, so a late drawing is dropped. */
const box = { inline: false, rect: null, done: () => {}, kind: MATRIX_KINDS[0][0], timer: 0, asked: null, busy: false, run: 0, url: '' };

const input = () => $('math-latex');

// ---------------------------------------------------------------- the drawing

function setImage(svg) {
  const image = $('math-image');
  if (box.url) URL.revokeObjectURL(box.url);
  box.url = svg ? svgUrl(svg) : '';
  if (svg) image.src = box.url;
  else image.removeAttribute('src');
  show(image, Boolean(svg));
}

/** Draws what is written now. While it can't be drawn, half typed, the
 * last drawing stays, faded. One drawing is asked for at a time. */
async function draw() {
  window.clearTimeout(box.timer);
  const latex = input().value;
  const wanted = withBoxes(latex, input().selectionStart);
  if (box.busy || wanted === box.asked) return;
  box.asked = wanted;
  const status = $('math-status');
  if (!latex.trim()) {
    setImage(null);
    status.textContent = 'Press a button or type LaTeX, e.g. \\frac{a}{b}. Use {{Table[Column]}} for live values.';
    status.classList.remove('error');
    return;
  }
  box.busy = true;
  const { run } = box;
  const r = await call('check_equation', { latex: wanted, draw: box.inline ? 'in_text' : 'own_line' });
  box.busy = false;
  if (run === box.run && r.kind === 'equation') {
    if (r.svg) setImage(r.svg);
    $('math-drawing').classList.toggle('old', !r.ok);
    status.textContent = r.ok ? boxesNote(latex) : r.message;
    status.classList.toggle('error', !r.ok);
  }
  // What was typed in the meantime.
  draw();
}

function drawSoon() {
  window.clearTimeout(box.timer);
  box.timer = window.setTimeout(draw, DRAW_DELAY);
}

// ---------------------------------------------------------------- the buttons

function put(latex) {
  const text = input();
  const change = putIn(text.value, text.selectionStart, text.selectionEnd, latex);
  typeOver(text, change.text, change.start, change.end);
  text.focus();
  text.setSelectionRange(change.caret, change.caret);
  draw();
}

const pieceButton = ([id, face, name, latex]) =>
  h('button', { class: face.length > 1 ? 'symbol wide' : 'symbol', type: 'button', title: name, 'aria-label': name, dataset: { piece: id }, onclick: () => put(latex) }, face);

/** The sizes of a matrix, as squares: the one pointed at is its last cell. */
function matrixSizes() {
  const cells = [];
  const mark = (row, column) => {
    for (const c of cells) c.el.classList.toggle('picked', c.row <= row && c.column <= column);
  };
  for (let row = 1; row <= MATRIX_MOST; row += 1) {
    for (let column = 1; column <= MATRIX_MOST; column += 1) {
      const name = `${row} × ${column} (rows × columns)`;
      const point = () => mark(row, column);
      const press = () => put(matrixLatex(row, column, box.kind));
      cells.push({ row, column, el: h('button', { class: 'eq-size', type: 'button', title: name, 'aria-label': name, onmouseenter: point, onfocus: point, onclick: press }) });
    }
  }
  const kinds = MATRIX_KINDS.map(([id, face, name]) =>
    h(
      'button',
      {
        class: 'symbol wide',
        type: 'button',
        title: name,
        'aria-label': name,
        'aria-pressed': String(id === box.kind),
        dataset: { kind: id },
        onclick: () => {
          box.kind = id;
          drawChoices(TOOLS.find((t) => t.sizes));
        },
      },
      face,
    ),
  );
  return [
    h('div', { class: 'panel-label' }, 'Brackets'),
    h('div', { class: 'symbol-grid' }, kinds),
    h('div', { class: 'panel-label' }, 'Rows and columns'),
    h('div', { class: 'eq-sizes', style: { gridTemplateColumns: `repeat(${MATRIX_MOST}, auto)` }, onmouseleave: () => mark(0, 0) }, cells.map((c) => c.el)),
  ];
}

function drawChoices(tool) {
  const groups = (list) => list.map(([name, pieces]) => [h('div', { class: 'panel-label' }, name), h('div', { class: 'symbol-grid' }, pieces.map(pieceButton))]);
  fill($('math-choices'), tool.sizes ? matrixSizes() : groups(tool.groups));
}

/** Shows what `tool` has to choose from, or folds it away again. */
function choose(tool, open = true) {
  for (const el of $('math-tools').children) {
    if (el.hasAttribute('aria-expanded')) el.setAttribute('aria-expanded', String(open && el.dataset.tool === tool?.id));
  }
  show($('math-choices'), open);
  if (open) drawChoices(tool);
  // The box may have grown past the window's foot.
  if (box.rect) placeNear($('popover-math'), box.rect);
}

function toolButton(tool) {
  const press = (e) => {
    if (tool.piece) put(tool.piece[3]);
    else choose(tool, e.currentTarget.getAttribute('aria-expanded') !== 'true');
  };
  return h(
    'button',
    { class: 'btn-subtle eq-tool', type: 'button', title: tool.tip || tool.name, 'aria-expanded': tool.piece ? null : 'false', dataset: { tool: tool.id }, onclick: press },
    h('span', { class: 'eq-face', 'aria-hidden': 'true' }, tool.face),
    h('span', null, tool.name),
  );
}

// ---------------------------------------------------------------- the box

/** Starts the equation with `piece`: one of `equationmodel.js`, put in, or
 * the id of a button, whose choices show. */
function begin(piece) {
  if (typeof piece === 'string') choose(TOOLS.find((t) => t.id === piece));
  else if (piece) put(piece[3]);
}

/** Opens the box near `rect` for an equation, `inline` or on a line of its
 * own. `done(latex)` gets it when it is finished, not when it is left empty.
 * A box that is open already goes on with `piece`, if there is one. */
export function openEquationBox(rect, { inline, latex, piece, done }) {
  const pop = $('popover-math');
  if (piece && !pop.classList.contains('hidden')) {
    begin(piece);
    return;
  }
  Object.assign(box, { inline, done, asked: null, rect, run: box.run + 1 });
  $('math-title').textContent = inline ? 'Inline equation' : 'Display equation';
  input().value = latex || '';
  setImage(null);
  $('math-drawing').classList.remove('old');
  choose(null, false);
  input().focus();
  draw();
  begin(piece);
  hideOnOutsideClick(pop);
}

function finish() {
  show($('popover-math'), false);
  const latex = input().value.trim();
  if (latex) box.done(latex);
}

function onKey(e) {
  if (e.isComposing) return;
  if (e.key === 'Enter' && e.ctrlKey) {
    e.preventDefault();
    finish();
  } else if (e.key === 'Tab') {
    const text = input();
    const to = nextStop(text.value, text.selectionStart, e.shiftKey);
    if (to === null) return;
    e.preventDefault();
    text.setSelectionRange(to, to);
    draw();
  }
}

export function initEquationBox() {
  const pop = $('popover-math');
  fill($('math-tools'), TOOLS.map(toolButton));
  // The cursor and the selection in the equation stay for the buttons.
  pop.addEventListener('mousedown', (e) => {
    if (e.target !== input()) e.preventDefault();
  });
  input().addEventListener('input', drawSoon);
  input().addEventListener('keydown', onKey);
  // The drawing shows which empty box has the cursor.
  for (const event of ['keyup', 'mouseup']) input().addEventListener(event, () => emptyBoxes(input().value).length && drawSoon());
  $('math-insert').addEventListener('click', finish);
}
