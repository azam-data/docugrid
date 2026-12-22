// Find and replace (Phase 11): one bar over the report for the pages and
// the classic editor. The app core searches (`find`, `replace`), so both
// editors and the agents find the same things; this file keeps which match
// is the current one and has the editor on show mark them.
import { $, show, toast } from './dom.js';
import { emit, on, setState, store } from './store.js';
import { call, callInOrder, settled } from './ipc.js';
import { reloadDocument, reportFind } from './editor.js';
import { editorMode, focusDocument, pagesFind } from './pageedit.js';
import { afterReplace, firstFrom, foundLabel, leftNote, stepFrom } from './findmodel.js';

/** How long typing in the box must pause before a search. */
const SEARCH_AFTER_MS = 150;
/** The same after a change to the report while the bar is open. */
const AGAIN_AFTER_MS = 500;
/** Longest selection that opening the bar takes as the text to find. */
const MAX_TAKEN = 100;

const bar = {
  open: false,
  /** The matches listed (`places`), how many there are in all, and which
   * is the current one (-1 for none). */
  places: [],
  total: 0,
  current: -1,
  /** Editor position the search goes on from. */
  from: 0,
  timer: 0,
  /** Bumped by each search, so a late answer is dropped. */
  seq: 0,
};

const query = () => ({
  text: $('find-text').value,
  match_case: $('find-case').checked,
  whole_words: $('find-words').checked,
});

/** Has the editor on show mark the matches; `go` also selects the current
 * one and brings it on screen. */
function mark(go) {
  const pages = editorMode() === 'pages';
  pagesFind.mark(pages ? bar.places : [], bar.current, go);
  reportFind.mark(pages ? [] : bar.places, bar.current, go);
}

function paint(left = null) {
  const typed = $('find-text').value !== '';
  $('find-count').textContent = typed ? foundLabel(bar.current, bar.total) : '';
  $('find-count').classList.toggle('none', typed && !bar.total);
  if (left || !typed) {
    const note = left ? leftNote(left) : '';
    $('find-left').textContent = note;
    show($('find-left'), note !== '');
  }
  const any = bar.places.length > 0;
  for (const id of ['find-prev', 'find-next', 'find-one', 'find-all']) $(id).disabled = !any;
}

/** Searches again. `pick(places)` says which match is then the current
 * one; `go` shows it. */
async function search(pick, go) {
  window.clearTimeout(bar.timer);
  const seq = ++bar.seq;
  const q = query();
  if (!q.text) {
    Object.assign(bar, { places: [], total: 0, current: -1 });
    paint();
    mark(false);
    return;
  }
  // The last keys typed in the report must be in the app core first.
  await settled();
  const r = await call('find', q);
  if (seq !== bar.seq || !bar.open) return;
  const found = r.kind === 'found' ? r : { matches: [], total: 0, left: {} };
  bar.places = found.matches.map((m) => m.at);
  bar.total = found.total;
  bar.current = pick(bar.places);
  paint(found.left);
  mark(go);
}

const nearest = (places) => firstFrom(reportFind.spots(places), bar.from);

function searchSoon(delay, go) {
  window.clearTimeout(bar.timer);
  bar.timer = window.setTimeout(() => search(nearest, go), delay);
}

/** Goes to match `i` of those listed. */
function goTo(i) {
  if (i < 0) return;
  bar.current = i;
  const spot = reportFind.spots([bar.places[i]])[0];
  if (spot) bar.from = spot.from;
  paint();
  mark(true);
}

/** The next match, or the one before (`back`). With the keyboard in the
 * report (`fromCaret`), the search goes on from the caret there. */
export async function findStep(back, fromCaret = false) {
  if (!bar.open) {
    return openFind();
  }
  let from = bar.current;
  if (fromCaret) {
    const start = await startOfSelection();
    const spots = reportFind.spots(bar.places);
    const here = spots[bar.current];
    if (!here || here.from !== start) {
      from = firstFrom(spots, start);
      if (!back) return goTo(from);
    }
  }
  return goTo(stepFrom(from, bar.places.length, back));
}

const startOfSelection = async () => (editorMode() === 'pages' ? pagesFind.start() : reportFind.start());

async function replace(all) {
  const old = bar.places[bar.current];
  if (!all && !old) return;
  const q = query();
  const withText = $('find-with').value;
  const r = await callInOrder('replace', { ...q, with: withText, at: all ? null : old });
  if (r.kind !== 'replaced') {
    toast(r.message || 'The text could not be replaced.', 'error');
    return;
  }
  setState(r.state);
  if (r.count) {
    await reloadDocument();
    pagesFind.changed();
  }
  if (all) toast(r.count === 1 ? 'Replaced 1 match. Undo brings it back.' : `Replaced ${r.count.toLocaleString('en')} matches. One Undo brings them all back.`);
  const at = bar.current;
  await search((places) => (all || !r.count ? nearest(places) : afterReplace(places, at, old, withText)), true);
}

/** Opens the bar (Ctrl+F; `replacing`, Ctrl+H, with its second line) with
 * the selected words as the text to find. */
export async function openFind(replacing = false) {
  if (store.workspace !== 'document') emit('show-workspace', 'document');
  const pages = editorMode() === 'pages';
  const taken = pages ? await pagesFind.selected() : reportFind.selected();
  bar.open = true;
  bar.from = await startOfSelection();
  show($('find-bar'), true);
  if (replacing) showReplace(true);
  const box = $('find-text');
  if (taken && taken.length <= MAX_TAKEN && !/[\n\ufffc]/.test(taken)) box.value = taken;
  const field = replacing && box.value ? $('find-with') : box;
  field.focus();
  field.select();
  search(nearest, box.value !== '');
}

export function closeFind() {
  if (!bar.open) return;
  bar.open = false;
  bar.seq += 1;
  window.clearTimeout(bar.timer);
  Object.assign(bar, { places: [], total: 0, current: -1 });
  show($('find-bar'), false);
  mark(false);
  focusDocument();
}

function showReplace(on_) {
  show($('find-replace'), on_);
  $('find-more').setAttribute('aria-expanded', String(on_));
  $('find-more').textContent = on_ ? '▾' : '▸';
}

function onKey(e) {
  if (e.isComposing) return;
  if (e.key === 'Escape') {
    e.preventDefault();
    e.stopPropagation();
    closeFind();
  } else if (e.key === 'Enter' && e.target.id === 'find-text') {
    e.preventDefault();
    findStep(e.shiftKey);
  } else if (e.key === 'Enter' && e.target.id === 'find-with') {
    e.preventDefault();
    replace(false);
  }
}

export function initFind() {
  $('find-text').addEventListener('input', () => searchSoon(SEARCH_AFTER_MS, true));
  for (const id of ['find-case', 'find-words']) $(id).addEventListener('change', () => search(nearest, true));
  $('find-prev').addEventListener('click', () => findStep(true));
  $('find-next').addEventListener('click', () => findStep(false));
  $('find-one').addEventListener('click', () => replace(false));
  $('find-all').addEventListener('click', () => replace(true));
  $('find-close').addEventListener('click', closeFind);
  $('find-more').addEventListener('click', () => showReplace($('find-replace').classList.contains('hidden')));
  $('find-bar').addEventListener('keydown', onKey);
  const again = () => {
    if (bar.open) searchSoon(AGAIN_AFTER_MS, false);
  };
  on('document-changed', again);
  on('calc-changed', again);
  on('editor-mode', () => {
    if (bar.open) mark(false);
  });
  paint();
}
