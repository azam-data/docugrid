// Find and replace in the SQL Editor and the Steps Editor (Phase 13): a bar
// over the editor's corner, like the report's own (find.js). The app core
// searches, with the same rules as in the report; the editor marks the
// matches and changes the text.
import { h, show } from './dom.js';
import { call } from './ipc.js';
import { firstFrom, foundLabel, stepFrom } from './findmodel.js';
import { replaceMatches } from './sqltext.js';

/** How long typing must pause before a search. */
const SEARCH_AFTER_MS = 150;
/** Longest selection that opening the bar takes as the text to find. */
const MAX_TAKEN = 100;

/**
 * The bar for one editor. `editor` gives: `text()`, `from()` (the caret),
 * `selected()`, `put(text, start, end)`, `mark(go)` (draws the matches of
 * `marks()`; `go` also shows the current one) and `leave()`.
 */
export function findBar(editor) {
  const button = (label, title, run, attrs = {}) => h('button', { class: 'btn-subtle btn-xs', type: 'button', title, onclick: run, ...attrs }, label);
  const field = (id, label) => h('input', { id, type: 'text', dir: 'auto', spellcheck: 'false', autocomplete: 'off', placeholder: label, 'aria-label': label });
  const what = field('dd-find-text', 'Find');
  const by = field('dd-find-with', 'Replace with');
  const matchCase = h('input', { id: 'dd-find-case', type: 'checkbox' });
  const wholeWords = h('input', { id: 'dd-find-words', type: 'checkbox' });
  const count = h('span', { id: 'dd-find-count', class: 'find-count', role: 'status' });
  const steps = [
    button('↑', 'Previous match (Shift+Enter, Shift+F3)', () => step(true), { id: 'dd-find-prev', 'aria-label': 'Previous match' }),
    button('↓', 'Next match (Enter, F3)', () => step(false), { id: 'dd-find-next', 'aria-label': 'Next match' }),
  ];
  const changes = [
    button('Replace', 'Replace this match and go to the next (Enter)', () => replaceOne(), { id: 'dd-find-one' }),
    button('Replace all', 'Replace every match. Ctrl+Z in the editor brings them back.', () => replaceAll(), { id: 'dd-find-all' }),
  ];
  const el = h(
    'div',
    { id: 'dd-find', class: 'find-bar hidden', role: 'search', 'aria-label': 'Find and replace in the editor' },
    h('div', { class: 'find-row' }, what, count, steps, button('✕', 'Close (Escape)', () => shut(), { 'aria-label': 'Close find' })),
    h('div', { class: 'find-row' }, by, changes),
    h(
      'div',
      { class: 'find-row' },
      h('label', { title: 'Tell capital and small letters apart' }, matchCase, ' Match case'),
      h('label', { title: 'Leave out matches inside longer words' }, wholeWords, ' Whole words'),
    ),
  );

  let isOpen = false;
  let matches = [];
  let current = -1;
  let timer = 0;
  /** Bumped by each search, so a late answer is dropped. */
  let seq = 0;

  const paint = (go) => {
    const typed = what.value !== '';
    count.textContent = typed ? foundLabel(current, matches.length) : '';
    count.classList.toggle('none', typed && !matches.length);
    for (const b of [...steps, ...changes]) b.disabled = !matches.length;
    editor.mark(go);
  };

  /** Searches again; the first match from `from` on is then the current one. */
  const search = async (from, go) => {
    window.clearTimeout(timer);
    seq += 1;
    const mine = seq;
    const text = editor.text();
    const r = what.value
      ? await call('find_in_text', { text, find: what.value, match_case: matchCase.checked, whole_words: wholeWords.checked })
      : { matches: [] };
    if (mine !== seq || !isOpen || text !== editor.text()) return;
    matches = r.matches || [];
    current = firstFrom(matches.map((m) => ({ from: m.start })), from);
    paint(go);
  };

  const searchSoon = (go) => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => search(editor.from(), go), SEARCH_AFTER_MS);
  };

  const step = (back) => {
    if (!matches.length) return;
    current = stepFrom(current, matches.length, back);
    paint(true);
  };

  const replaceOne = async () => {
    const match = matches[current];
    if (!match) return;
    matches = [];
    editor.put(by.value, match.start, match.end);
    by.focus();
    await search(match.start + by.value.length, true);
  };

  const replaceAll = async () => {
    if (!matches.length) return;
    const n = matches.length;
    const all = replaceMatches(editor.text(), matches, by.value);
    matches = [];
    editor.put(all.text, all.start, all.end);
    by.focus();
    await search(all.start, false);
    count.textContent = `Replaced ${n.toLocaleString('en')}`;
    count.classList.remove('none');
  };

  const open = () => {
    const taken = editor.selected();
    if (taken && taken.length <= MAX_TAKEN && !taken.includes('\n')) what.value = taken;
    isOpen = true;
    show(el, true);
    what.focus();
    what.select();
    search(editor.from(), what.value !== '');
  };

  const shut = () => {
    isOpen = false;
    seq += 1;
    window.clearTimeout(timer);
    matches = [];
    current = -1;
    show(el, false);
    editor.mark(false);
    editor.leave();
  };

  what.addEventListener('input', () => searchSoon(true));
  for (const box of [matchCase, wholeWords]) box.addEventListener('change', () => search(editor.from(), true));

  /** The bar's keys, and those that open it from the editor. */
  const onKey = (e) => {
    if (e.isComposing) return;
    const mod = (e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey;
    const key = e.key.toLowerCase();
    let run = null;
    if (mod && key === 'f') run = open;
    else if (mod && key === 'h') run = () => (open(), what.value && by.focus());
    else if (!isOpen) return;
    else if (key === 'f3') run = () => step(e.shiftKey);
    else if (key === 'escape') run = shut;
    else if (key === 'enter' && e.target === what) run = () => step(e.shiftKey);
    else if (key === 'enter' && e.target === by) run = replaceOne;
    if (!run) return;
    // Not for the dialog around the editor, or the report's own bar.
    e.preventDefault();
    e.stopPropagation();
    run();
  };

  return {
    el,
    open,
    onKey,
    marks: () => ({ matches, current }),
    /** The text was typed in: the old matches no longer hold. */
    changed: () => {
      if (!isOpen) return;
      matches = [];
      searchSoon(false);
    },
  };
}
