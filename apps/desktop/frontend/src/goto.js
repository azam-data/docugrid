// Go to a page or a heading (Phase 13; Ctrl+G or Home › Go to): a small box
// over the report's corner, where Find opens too. It goes to the place in
// the editor on show and closes.
import { $, show, toast } from './dom.js';
import { emit, store } from './store.js';
import { editorCommands, headingList, reportFind } from './editor.js';
import { closeFind } from './find.js';
import { editorMode, focusDocument, goToPage, pagesFinal, pagesReview, pagesView } from './pageedit.js';
import { currentPageMap } from './sheets.js';
import { goToRows } from './gotomodel.js';
import { picker } from './picker.js';

/** What the box can go to; read once when it opens. */
let places = { pages: 0, numbers: [], headings: [] };

function readPlaces() {
  const map = currentPageMap();
  const numbers = map?.numbers || [];
  const pageOf = new Map((map?.blocks || []).map((b) => [b.id, numbers[b.page - 1]]));
  places = {
    // The pages on show are newer than the map, which waits for a pause.
    pages: editorMode() === 'pages' ? pagesView.sizes().length : Math.max(1, numbers.length),
    numbers,
    headings: headingList().map(({ id, line }) => ({ id, line, page: pageOf.get(id) })),
  };
}

function toPage(page) {
  if (editorMode() === 'pages') {
    goToPage(page);
    return;
  }
  // The classic editor has no pages: the first block that starts there, or
  // else the one that runs over it.
  const blocks = currentPageMap()?.blocks || [];
  const block = blocks.find((b) => b.page === page + 1) || blocks.find((b) => b.end >= page + 1);
  if (!block || !editorCommands.placeCaret(block.id, 0)) toast('Nothing in the text is on that page yet.');
}

async function toHeading(id) {
  const place = { block: id, slot: 'body', start: 0, end: 0 };
  if (editorMode() !== 'pages') {
    reportFind.go(place, id);
    return;
  }
  // On screen with room above it, then the caret at its start.
  await pagesReview.go(null, id);
  if (!pagesFinal.on()) pagesReview.go(place, id);
}

let box = null;

function close() {
  show($('goto-bar'), false);
  box.clear();
}

/** Opens the box, with every heading listed. */
export function openGoTo() {
  if (store.workspace !== 'document') emit('show-workspace', 'document');
  closeFind();
  readPlaces();
  show($('goto-bar'), true);
  $('goto-text').focus();
  $('goto-text').select();
  box.draw();
}

export function initGoTo() {
  box = picker($('goto-text'), $('goto-list'), {
    rows(text) {
      const rows = goToRows(text, places);
      if (rows.length) return rows;
      return text ? 'No heading has these words. Ctrl+F looks in all of the text.' : 'Type a page number. Headings are listed here once the report has some.';
    },
    take({ page, block }) {
      close();
      focusDocument();
      if (block) toHeading(block);
      else toPage(page);
    },
    leave() {
      close();
      focusDocument();
    },
  });
  $('goto-close').addEventListener('click', () => {
    close();
    focusDocument();
  });
  // Working elsewhere closes it, as a menu.
  $('goto-bar').addEventListener('focusout', (e) => {
    if (!$('goto-bar').contains(e.relatedTarget)) close();
  });
}
