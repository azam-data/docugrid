// Comments (Phase TC): written on the selected words or on a whole table,
// chart, picture or paragraph, and shown in a margin beside the editor, each
// at the height of what it is on. The app core keeps them (`comments`); the
// words name theirs in a mark (schema.js), so they stay together as the text
// changes. Every change goes through the classic editor's document
// (`reportComments`), so it is an undo step like any other.
import { $, fill, h, randomHex, show, toast } from './dom.js';
import { on, store } from './store.js';
import { call } from './ipc.js';
import { dialog } from './calc.js';
import { askWriting } from './writing.js';
import { reportComments } from './editor.js';
import { editorMode, focusDocument, pagesComments, pagesText } from './pageedit.js';
import { inTextOrder, markAt, placeCards, said, stamp } from './commentsmodel.js';

/** How long after a change the margin follows. */
const AFTER_MS = 150;
/** Space between two cards (CSS pixels). */
const GAP = 8;
/** The comment being written, among the ids of the others. */
const DRAFT = 'draft';

const margin = {
  list: [],
  /** Shown or hidden by the user; null: shown when there are comments. */
  wanted: null,
  resolved: false,
  /** The comment in use, whose card stands beside its words. */
  now: null,
  /** The form open on a card: `{ id, el }`; one at a time. */
  form: null,
  /** The user's name on their comments. */
  name: '',
  /** What is coloured on the pages, `{ id, mark, at }`, for clicks. */
  marks: [],
  /** Whether any words may be coloured now, in either editor. */
  coloured: false,
  /** Each card's height in the text, as last known. */
  tops: new Map(),
  /** Where each is in the text, by its id. */
  order: new Map(),
  timer: 0,
  seq: 0,
};

const pages = () => editorMode() === 'pages';
const editor = () => $(pages() ? 'page-editor' : 'classic-editor');
const isOpen = () => margin.wanted ?? margin.list.some((c) => !c.resolved);
const shownList = () => margin.list.filter((c) => margin.resolved || !c.resolved);

function refreshSoon(delay = AFTER_MS) {
  window.clearTimeout(margin.timer);
  margin.timer = window.setTimeout(refresh, delay);
}

async function refresh() {
  margin.seq += 1;
  const { seq } = margin;
  // A report without comments costs nothing while typing.
  if (store.state?.comments || margin.list.length) {
    const r = await call('comments');
    if (seq !== margin.seq || r.kind !== 'comments') return;
    margin.list = r.comments;
  }
  const open = isOpen() && store.workspace === 'document';
  show($('comments-panel'), open);
  $('btn-comments').classList.toggle('btn-active', open);
  $('btn-comments').setAttribute('aria-pressed', String(open));
  if (open) await place(seq);
  else if (margin.coloured) {
    margin.coloured = false;
    margin.marks = [];
    pagesComments.draw([], () => '');
    reportComments.mark([]);
  }
}

// ---------------------------------------------------------------- where they are

/** Each comment shown, with what it is on: `{ id, from, places }` with the
 * stretches of text, or `{ id, from, block }`. */
function targets() {
  const shown = shownList();
  const words = reportComments.words();
  const blocks = reportComments.blocks();
  const out = shown.map(({ id, block }) => {
    const mine = words.filter((w) => w.ids.includes(id));
    return mine.length ? { id, from: mine[0].from, spots: mine } : { id, from: blocks.get(block) ?? null, block };
  });
  const draft = margin.form?.id === DRAFT && reportComments.draft();
  if (draft) out.push({ id: DRAFT, ...draft });
  return out.filter((t) => t.from !== null);
}

/** The boxes on the pages of `list` (`targets`), as `{ id, whole, at }`. */
async function boxesOnPages(list) {
  // Text with two comments is asked for once: stretches must not overlap.
  const texts = new Map();
  for (const t of list) {
    for (const { place } of t.id === DRAFT ? [] : t.spots || []) {
      const key = JSON.stringify(place);
      if (!texts.has(key)) texts.set(key, { place, ids: [] });
      texts.get(key).ids.push(t.id);
    }
  }
  const pieces = [...texts.values()].slice(0, 2000);
  const draft = list.find((t) => t.id === DRAFT)?.spots || [];
  const whole = list.filter((t) => t.block);
  const none = { marks: [], figures: [] };
  const [a, b, c] = await Promise.all([
    pieces.length ? call('live_marks', { places: pieces.map((p) => p.place) }) : none,
    draft.length ? call('live_marks', { places: draft.map((s) => s.place) }) : none,
    whole.length ? call('live_blocks', { blocks: [...new Set(whole.map((t) => t.block))] }) : none,
  ]);
  return [
    ...(a.marks || []).flatMap(({ mark, at }) => pieces[mark].ids.map((id) => ({ id, at }))),
    ...(b.marks || []).map(({ at }) => ({ id: DRAFT, at })),
    // An equation's box has no width of its own.
    ...(c.figures || []).flatMap((f) => whole.filter((t) => t.block === f.block).map(({ id }) => ({ id, whole: true, at: { ...f, right: Math.max(f.right, f.left + 60) } }))),
  ];
}

/** Colours the words and puts the cards beside them. */
async function place(seq) {
  margin.coloured = true;
  const list = targets();
  const tops = new Map();
  const keep = (id, top) => {
    if (!(tops.get(id) <= top)) tops.set(id, top);
  };
  if (pages()) {
    const boxes = await boxesOnPages(list);
    if (seq !== margin.seq) return;
    margin.marks = boxes.map((b, mark) => ({ ...b, mark }));
    for (const { id, at } of boxes) {
      const top = pagesComments.top(at.page, at.top);
      if (top !== null) keep(id, top);
    }
    drawMarks();
  } else {
    const now = (id) => id === margin.now;
    reportComments.mark(list.filter((t) => t.id !== DRAFT).flatMap((t) => (t.block ? [{ from: t.from, to: null, now: now(t.id) }] : t.spots.map(({ from, to }) => ({ from, to, now: now(t.id) })))));
    const host = editor();
    const edge = host.getBoundingClientRect().top - host.scrollTop;
    for (const t of list) keep(t.id, (reportComments.box(t.from, Boolean(t.block))?.top ?? edge) - edge);
  }
  margin.tops = tops;
  margin.order = new Map(list.map((t) => [t.id, t.from]));
  drawCards();
}

const drawMarks = () => pagesComments.draw(margin.marks, (m) => `live-comment${m.whole ? ' whole' : ''}${m.id === margin.now || m.id === DRAFT ? ' comment-now' : ''}`);

// ---------------------------------------------------------------- the cards

const button = (label, onclick, cls = 'btn-subtle') => h('button', { class: `${cls} btn-xs`, type: 'button', onclick }, label);

const saying = ({ author, created, text }) => [
  h('div', { class: 'comment-head' }, h('strong', { dir: 'auto' }, author), h('span', { class: 'muted' }, said(created, new Date()))),
  h('div', { class: 'comment-text', dir: 'auto' }, text),
];

/** A box to write in, with the name asked for the first time. `send(text)`
 * is what its button does. */
function openForm(id, label, text, send) {
  const box = h('textarea', { rows: 3, dir: 'auto', 'aria-label': label });
  box.value = text;
  const name = margin.name ? null : h('input', { type: 'text', maxlength: '80', placeholder: 'Your name, shown on your comments', 'aria-label': 'Your name' });
  const submit = async () => {
    if (!box.value.trim()) {
      box.focus();
      return;
    }
    if (name && !(await setName(name.value))) {
      name.focus();
      return;
    }
    send(box.value.trim());
    closeForm();
    focusDocument();
  };
  const el = h('div', { class: 'comment-form' }, box, name, h('div', { class: 'comment-actions' }, button(label, submit, 'btn-primary'), button('Cancel', cancel)));
  el.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') cancel();
    else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey || e.target === name)) submit();
    else return;
    e.preventDefault();
    e.stopPropagation();
  });
  margin.form = { id, el };
  margin.now = id;
  refreshSoon(0);
  // It is on the page once the cards are drawn.
  margin.focusForm = true;
}

function closeForm() {
  if (margin.form?.id === DRAFT) reportComments.dropDraft();
  margin.form = null;
  refreshSoon(0);
}

function cancel() {
  closeForm();
  focusDocument();
}

const signed = (text) => ({ author: margin.name, text, created: stamp(new Date()) });

function actions(c) {
  const change = (next, label) => reportComments.change({ ...c, ...next }, label);
  return h(
    'div',
    { class: 'comment-actions' },
    c.resolved ? null : button('Reply', () => openForm(c.id, 'Reply', '', (text) => change({ replies: [...(c.replies || []), signed(text)] }, 'Reply'))),
    c.resolved ? null : button('Edit', () => openForm(c.id, 'Save', c.text, (text) => change({ text }, 'Edit comment'))),
    button(c.resolved ? 'Reopen' : 'Resolve', () => change({ resolved: !c.resolved }, c.resolved ? 'Reopen comment' : 'Resolve comment')),
    button('Delete', () => {
      margin.now = null;
      reportComments.remove(c.id);
    }),
  );
}

function card(c) {
  const now = c.id === margin.now;
  const el = h(
    'div',
    { class: `comment-card${now ? ' now' : ''}${c.resolved ? ' resolved' : ''}`, 'data-id': c.id, role: 'group', tabindex: '0', 'aria-label': c.author ? `Comment by ${c.author}` : 'New comment' },
    c.text ? saying(c) : null,
    c.resolved ? h('div', { class: 'muted' }, 'Resolved') : null,
    (c.replies || []).map((r) => h('div', { class: 'comment-reply' }, saying(r))),
    margin.form?.id === c.id ? margin.form.el : now && actions(c),
  );
  const use = (e) => {
    if (c.id === DRAFT || e.target.closest('button, textarea, input') || margin.now === c.id) return;
    useComment(c.id, true);
  };
  el.addEventListener('click', use);
  el.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') use(e);
  });
  return el;
}

function drawCards() {
  const list = shownList();
  if (margin.form?.id === DRAFT) list.push({ id: DRAFT });
  const inOrder = inTextOrder(list, margin.order);
  const open = margin.list.filter((c) => !c.resolved).length;
  const done = margin.list.length - open;
  $('comments-count').textContent = open ? String(open) : '';
  show($('comments-done').parentElement, done > 0);
  $('comments-done').checked = margin.resolved;
  $('comments-done-count').textContent = `Show resolved (${done})`;
  // Drawing the cards again takes the keyboard from the form or the card.
  const typing = margin.form?.el.contains(document.activeElement) ? document.activeElement : null;
  const held = typing ? null : document.activeElement?.closest?.('.comment-card')?.dataset.id;
  const cards = inOrder.map(card);
  fill($('comment-track'), cards.length ? cards : h('p', { class: 'muted comments-none' }, 'No comments. Select words, or a table, chart or picture, and press New comment.'));
  if (margin.focusForm) margin.form?.el.querySelector('textarea').focus({ preventScroll: true });
  else if (typing) typing.focus({ preventScroll: true });
  else if (held) cards.find((el) => el.dataset.id === held)?.focus({ preventScroll: true });
  margin.focusForm = false;
  const tops = placeCards(
    inOrder.map((c) => margin.tops.get(c.id) ?? null),
    cards.map((el) => el.offsetHeight),
    GAP,
    inOrder.findIndex((c) => c.id === margin.now),
  );
  cards.forEach((el, i) => {
    el.style.top = `${tops[i]}px`;
  });
  follow();
}

/** Scrolls the margin with the text. */
function follow() {
  if ($('comments-panel').classList.contains('hidden')) return;
  const cards = $('comment-cards');
  cards.scrollTop = 0; // the browser scrolls to what gets the keyboard
  const aside = editor().getBoundingClientRect().top - cards.getBoundingClientRect().top;
  $('comment-track').style.transform = `translateY(${aside - editor().scrollTop}px)`;
}

/** Puts comment `id` in use (null: none); `go` brings its words on screen. */
function useComment(id, go = false) {
  if (margin.now === id || margin.form) return;
  margin.now = id;
  if (go && id) {
    const box = margin.marks.find((m) => m.id === id);
    if (pages()) {
      if (box) pagesComments.show(box.at);
    } else {
      const at = targets().find((t) => t.id === id);
      const y = at && reportComments.box(at.from, Boolean(at.block))?.top;
      const view = editor().getBoundingClientRect();
      if (y !== undefined && (y < view.top || y > view.bottom - 40)) editor().scrollTop += y - view.top - view.height / 3;
    }
  }
  refreshSoon(0);
}

// ---------------------------------------------------------------- commands

/** The user's name on their comments; false when it can't be that. */
async function setName(value) {
  const name = value.trim();
  if (!name) {
    toast('Type the name to show on your comments first.', 'error');
    return false;
  }
  return askWriting('set_writing_settings', { name });
}

function changeName() {
  dialog('Your name', 'Shown on the comments you write from now on, in all your reports.', [{ id: 'name', label: 'Name', value: margin.name }], 'Save', ({ name }) => setName(name));
}

/** Opens the form for a comment on what is selected. */
export async function newComment() {
  if (margin.form) {
    margin.focusForm = true;
    refreshSoon(0);
    return;
  }
  const block = pagesComments.block();
  const started = block ? reportComments.start(block) : await pagesText.read(() => reportComments.start());
  if (!started) {
    toast('Select the words to comment on, or a table, chart or picture, first.');
    return;
  }
  margin.wanted = true;
  openForm(DRAFT, 'Comment', '', (text) => {
    const id = `c${randomHex(12)}`;
    if (reportComments.add({ id, ...signed(text) })) margin.now = id;
    else toast('What this comment was on is gone.', 'error');
  });
}

function toggle() {
  margin.wanted = !isOpen();
  refreshSoon(0);
}

export function initComments() {
  $('btn-comments').addEventListener('click', toggle);
  $('comments-close').addEventListener('click', toggle);
  $('comments-name').addEventListener('click', changeName);
  $('comments-done').addEventListener('change', (e) => {
    margin.resolved = e.target.checked;
    refreshSoon(0);
  });
  on('writing-settings', ({ name }) => {
    margin.name = name;
  });
  on('document-loaded', () => {
    Object.assign(margin, { list: [], wanted: null, now: null, form: null, marks: [], tops: new Map() });
    refreshSoon(0);
  });
  for (const event of ['document-changed', 'page-count', 'editor-mode', 'pages-zoomed', 'show-workspace']) on(event, () => refreshSoon());
  window.addEventListener('resize', () => refreshSoon());
  for (const id of ['page-editor', 'classic-editor']) $(id).addEventListener('scroll', follow, { passive: true });
  $('comment-cards').addEventListener('scroll', follow);
  $('comment-cards').addEventListener('wheel', (e) => editor().scrollBy(0, e.deltaY), { passive: true });
  $('page-editor').addEventListener('click', (e) => {
    const point = margin.marks.length && pagesComments.point(e.clientX, e.clientY);
    if (point) useComment(margin.marks[markAt(margin.marks, point)]?.id ?? null);
  });
  $('editor').addEventListener('click', (e) => {
    if (!$('comments-panel').classList.contains('hidden')) useComment(e.target.closest('.comment-mark')?.dataset.comment ?? null);
  });
}
