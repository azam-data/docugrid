// The review pane (Phase TC): the tracked changes and the open comments in
// the order of the text, to go through them and accept or reject each
// change, or all of them. The app core lists and settles the changes
// (`changes`, `settle_changes`). Also "Final text": the pages as they are
// with every change accepted, only to be read.
import { $, fill, h, show, toast } from './dom.js';
import { on, setState, store } from './store.js';
import { call, callInOrder, settled } from './ipc.js';
import { reloadDocument, reportComments, reportFind } from './editor.js';
import { editorMode, focusDocument, pagesFinal, pagesFind, pagesReview, setEditorMode } from './pageedit.js';
import { openComment } from './comments.js';
import { said } from './commentsmodel.js';
import { describe, drawn, reviewCount, reviewItems, settledSaid, step } from './reviewmodel.js';

/** How long after a change to the report the pane follows. */
const AFTER_MS = 400;

const pane = {
  open: false,
  items: [],
  /** How many changes wait, also those not listed. */
  total: 0,
  /** The id of the item in use. */
  now: null,
  timer: 0,
  /** Bumped by each refresh, so a late answer is dropped. */
  seq: 0,
};

const indexOf = (id) => pane.items.findIndex((i) => i.id === id);
const current = () => indexOf(pane.now);
const colorOf = (name) => (store.state?.change_authors || []).find((a) => a.name === name)?.color;

// ---------------------------------------------------------------- the list

async function refresh() {
  window.clearTimeout(pane.timer);
  if (!pane.open) return;
  const seq = ++pane.seq;
  // What was typed last must be in the app core first.
  await settled();
  const [a, b] = await Promise.all([call('changes'), call('comments')]);
  if (seq !== pane.seq || !pane.open) return;
  const changes = a.kind === 'changes' ? a.changes : [];
  const comments = b.kind === 'comments' ? b.comments : [];
  pane.total = a.total || 0;
  const blocks = reportComments.blocks();
  const words = new Map();
  for (const { ids, from } of reportComments.words()) for (const id of ids) if (!words.has(id)) words.set(id, from);
  const spots = reportFind.spots(changes.map((c) => c.place || { block: c.block, slot: 'caption' }));
  pane.items = reviewItems(
    changes,
    comments,
    (i) => spots[i]?.from ?? null,
    (c) => words.get(c.id) ?? blocks.get(c.block) ?? null,
  );
  paint();
}

function refreshSoon() {
  window.clearTimeout(pane.timer);
  if (pane.open) pane.timer = window.setTimeout(refresh, AFTER_MS);
}

const button = (label, onclick, title = '') => h('button', { class: 'btn-subtle btn-xs', type: 'button', onclick, ...(title && { title }) }, label);

function head(author, at, color) {
  const name = h('strong', { dir: 'auto' }, author);
  if (color) name.style.color = color;
  return h('div', { class: 'comment-head' }, name, h('span', { class: 'muted' }, said(at, new Date())));
}

function changeCard({ change }) {
  const { what, text } = describe(change);
  return [
    head(change.author, change.at, colorOf(change.author)),
    h('div', { class: 'review-what' }, what),
    text ? h('div', { class: `review-text ${change.kind}`, dir: 'auto' }, text) : null,
    h('div', { class: 'comment-actions' }, button('Accept', () => settle(true, [change.id])), button('Reject', () => settle(false, [change.id]))),
  ];
}

function commentCard({ comment }) {
  const replies = comment.replies?.length || 0;
  return [
    head(comment.author, comment.created),
    h('div', { class: 'review-what' }, replies ? `Comment, ${replies} ${replies === 1 ? 'reply' : 'replies'}` : 'Comment'),
    h('div', { class: 'review-text', dir: 'auto' }, comment.text),
    h('div', { class: 'comment-actions' }, button('Open', () => openComment(comment.id), 'Show it beside its words, to read or write replies'), button('Resolve', () => reportComments.change({ ...comment, resolved: true }, 'Resolve comment'))),
  ];
}

function card(item) {
  const now = item.id === pane.now;
  const what = item.change ? `${describe(item.change).what} by ${item.change.author}` : `Comment by ${item.comment.author}`;
  const el = h('div', { class: `review-card${now ? ' now' : ''}`, 'data-id': item.id, role: 'group', tabindex: '0', 'aria-label': what }, item.change ? changeCard(item) : commentCard(item));
  const use = (e) => {
    if (!e.target.closest('button')) goTo(indexOf(item.id));
  };
  el.addEventListener('click', use);
  el.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') use(e);
  });
  return el;
}

function paint() {
  const { items } = pane;
  const comments = items.filter((i) => i.comment).length;
  $('review-count').textContent = reviewCount(pane.total, comments);
  for (const id of ['review-prev', 'review-next']) $(id).disabled = !items.length;
  for (const id of ['review-accept-all', 'review-reject-all']) $(id).disabled = !pane.total;
  const held = document.activeElement?.closest?.('.review-card')?.dataset.id;
  const [from, to] = drawn(items.length, current());
  const more = (n, where) => (n > 0 ? h('p', { class: 'muted review-more' }, `${n.toLocaleString('en')} more ${where}`) : null);
  const left = pane.total - (items.length - comments);
  const cards = items.slice(from, to).map(card);
  const none = h('p', { class: 'muted comments-none' }, 'Nothing to review. Changes made while Track changes is on, and comments, are listed here.');
  fill($('review-list'), items.length ? [more(from, 'above'), cards, more(items.length - to + left, 'below')] : none);
  if (held) cards.find((el) => el.dataset.id === held)?.focus({ preventScroll: true });
}

// ---------------------------------------------------------------- going through it

/** Puts item `i` in use, and brings what it is on on screen. */
function goTo(i) {
  const item = pane.items[i];
  if (!item) return;
  pane.now = item.id;
  paint();
  $('review-list').querySelector('.now')?.scrollIntoView({ block: 'nearest' });
  showFinal(false);
  const { change, comment } = item;
  const spot = change ? change.place : reportComments.words().find((w) => w.ids.includes(comment.id))?.place;
  const block = (change || comment).block;
  if (editorMode() === 'pages') pagesReview.go(spot, block);
  else reportFind.go(spot, block);
}

/** The next change or comment, or the one before (`back`), from the one in
 * use or else from the cursor. */
export async function reviewStep(back) {
  if (!pane.open) await openReview(true);
  const caret = current() < 0 ? await (editorMode() === 'pages' ? pagesFind.start() : reportFind.start()) : 0;
  const i = step(pane.items, current(), back, caret);
  if (i < 0) toast('There are no changes or comments to go through.');
  else goTo(i);
}

/** Accepts or rejects the changes called `ids`, all without it, then goes
 * on to what is next. */
export async function settle(accept, ids = null) {
  const at = ids ? indexOf(ids[0]) : -1;
  const r = await callInOrder('settle_changes', { accept, ids });
  if (r.kind !== 'changes_settled') {
    toast(r.message || 'The changes could not be settled.', 'error');
    return;
  }
  setState(r.state);
  if (r.count) {
    await reloadDocument();
    pagesFind.changed();
  }
  if (!ids) toast(r.count ? settledSaid(r.count, accept) : 'There are no tracked changes.');
  else if (!r.count) toast('This change is not as it was any more. Look at it again, then choose.');
  if (!pane.open) return;
  await refresh();
  if (ids && r.count) goTo(Math.min(at, pane.items.length - 1));
}

/** Accepts or rejects the change in use; with none in use, goes to the
 * next one, so nothing is settled unseen. */
export function settleCurrent(accept) {
  const { change } = (pane.open && pane.items[current()]) || {};
  if (change) settle(accept, [change.id]);
  else reviewStep(false);
}

async function openReview(open) {
  pane.open = open;
  show($('review-panel'), open);
  $('btn-review').classList.toggle('btn-active', open);
  $('btn-review').setAttribute('aria-pressed', String(open));
  if (open) await refresh();
  else {
    pane.now = null;
    focusDocument();
  }
}

// ---------------------------------------------------------------- the final text

/** Shows the pages with every change accepted, only to be read, or with
 * the changes again. */
function showFinal(on_) {
  if (pagesFinal.on() === on_) return;
  if (on_ && editorMode() !== 'pages') setEditorMode('pages');
  pagesFinal.set(on_);
  show($('final-note'), on_);
  $('btn-final').classList.toggle('btn-active', on_);
  $('btn-final').setAttribute('aria-pressed', String(on_));
}

export function initReview() {
  $('btn-review').addEventListener('click', () => openReview(!pane.open));
  $('review-close').addEventListener('click', () => openReview(false));
  $('review-prev').addEventListener('click', () => reviewStep(true));
  $('review-next').addEventListener('click', () => reviewStep(false));
  $('review-accept-all').addEventListener('click', () => settle(true));
  $('review-reject-all').addEventListener('click', () => settle(false));
  $('btn-final').addEventListener('click', () => showFinal(!pagesFinal.on()));
  $('btn-final-off').addEventListener('click', () => showFinal(false));
  $('review-panel').addEventListener('keydown', (e) => {
    if (e.key === 'Escape') openReview(false);
  });
  on('document-loaded', () => {
    Object.assign(pane, { items: [], now: null });
    showFinal(false);
    refreshSoon();
  });
  on('document-changed', () => {
    // An edit needs its changes in sight, and places on the pages.
    showFinal(false);
    refreshSoon();
  });
  on('editor-mode', () => {
    if (editorMode() !== 'pages') showFinal(false);
  });
}
