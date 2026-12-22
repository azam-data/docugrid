// The status bar under the report (Phase 11): pages, words and characters,
// and the selection's share of them. Counted by the app core once typing
// or selecting pauses, never on a key.
import { $ } from './dom.js';
import { on } from './store.js';
import { call, settled } from './ipc.js';
import { selectedText } from './editor.js';
import { editorMode, pagesFind } from './pageedit.js';
import { countLabels } from './findmodel.js';

const COUNT_AFTER_MS = 900;
const SELECT_AFTER_MS = 250;

const bar = { pages: 0, all: null, part: null, allTimer: 0, partTimer: 0, partSeq: 0 };

function paint() {
  const labels = countLabels(bar.pages, bar.all, bar.part);
  for (const key of ['pages', 'words', 'characters']) $(`status-${key}`).textContent = labels[key];
  const n = bar.part || bar.all;
  $('status-characters').title = n ? `${n.characters_no_spaces.toLocaleString('en')} without spaces` : '';
}

async function countAll() {
  await settled();
  const r = await call('count_words');
  if (r.kind !== 'words') return;
  bar.all = r;
  paint();
}

async function countPart() {
  const seq = ++bar.partSeq;
  const text = await (editorMode() === 'pages' ? pagesFind.selected() : selectedText());
  const r = text ? await call('count_words', { text }) : null;
  if (seq !== bar.partSeq) return;
  const part = r && r.kind === 'words' ? r : null;
  if (!part && !bar.part) return;
  bar.part = part;
  paint();
}

export function initStatusBar() {
  const all = () => {
    window.clearTimeout(bar.allTimer);
    bar.allTimer = window.setTimeout(countAll, COUNT_AFTER_MS);
  };
  on('document-changed', all);
  on('calc-changed', all);
  on('selection-changed', () => {
    window.clearTimeout(bar.partTimer);
    bar.partTimer = window.setTimeout(countPart, SELECT_AFTER_MS);
  });
  on('page-count', (pages) => {
    if (pages === bar.pages) return;
    bar.pages = pages;
    paint();
  });
}
