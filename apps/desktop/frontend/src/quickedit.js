// Quicker editing (Phase 11 part 6): change case, the format painter and
// dragging the selected text, on the pages and in the classic editor. What
// they do to the document is in `quickdoc.js`; the pages follow the mouse
// themselves (`pageedit.js`, "dragging the selected text").
import { $, popMenu, toast } from './dom.js';
import { on } from './store.js';
import { editorView, formatSelection, setDropRunner } from './editor.js';
import { focusDocument, pagesText } from './pageedit.js';
import { changeCase, dropSelection, lookHere, paint } from './quickdoc.js';
import { CASES } from './quickmodel.js';

/** Runs `command` on the selection, on the pages after the keys before it.
 * A table cell's look and text are Calc's. */
function onSelection(command) {
  if (pagesText.inCell()) toast('A table cell’s text and look are changed in Tables & Calc.');
  else formatSelection(command);
}

// ---------------------------------------------------------------- case

/** Shift+F3 (`how` null: the next case) or one from the menu. */
export function toCase(how = null) {
  onSelection(() => {
    if (!changeCase(editorView(), how)) toast('Select the words to change first, or put the cursor in one.');
  });
}

function caseMenu(e) {
  const box = e.currentTarget.getBoundingClientRect();
  popMenu(CASES.map(([how, label]) => [label, () => toCase(how)]), box.left, box.bottom + 4, 'Change case', focusDocument);
}

// ---------------------------------------------------------------- format painter

/** The look being painted, or null; `keep`: until Escape (a double-click
 * on the button), not once. */
const painter = { look: null, keep: false };

function setPainter(look, keep = false) {
  Object.assign(painter, { look, keep });
  $('fmt-painter').classList.toggle('btn-active', Boolean(look));
  $('fmt-painter').setAttribute('aria-pressed', String(Boolean(look)));
  document.body.classList.toggle('painting', Boolean(look));
}

async function pressPainter(e) {
  // The second click of a double-click: go on until Escape.
  if (e.detail === 2) {
    painter.keep = true;
    if (painter.look) toast('Click or select what to format. Press Escape when done.');
    return;
  }
  if (painter.look) {
    setPainter(null);
    return;
  }
  painter.keep = false;
  const look = await pagesText.read(() => lookHere(editorView()));
  if (look) setPainter(look, painter.keep);
  else toast('Put the cursor in the text whose look you want first.');
}

/** The mouse has selected something, or put the cursor somewhere. */
function onSelected() {
  const { look, keep } = painter;
  if (!look) return;
  onSelection(() => paint(editorView(), look));
  if (!keep) setPainter(null);
}

// ---------------------------------------------------------------- start

export function initQuickEdit() {
  $('fmt-case').addEventListener('click', caseMenu);
  $('fmt-painter').addEventListener('click', pressPainter);
  for (const id of ['fmt-case', 'fmt-painter']) $(id).addEventListener('mousedown', (e) => e.preventDefault());
  on('mouse-selected', onSelected);
  setDropRunner(dropSelection);
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && painter.look) setPainter(null);
  });
}
