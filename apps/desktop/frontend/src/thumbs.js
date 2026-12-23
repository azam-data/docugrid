// The page thumbnails panel (Phase 11 part 4): every page of the report
// small, to see the whole layout and jump to a page. It shows the page
// editor's own pictures (`pagesView`), fetched only for the thumbnails on
// screen and only once typing pauses, so a key never waits for them.
import { $, h, show } from './dom.js';
import { on } from './store.js';
import { editorMode, focusDocument, pagesView, setEditorMode } from './pageedit.js';
import { thumbSize, thumbStep } from './pagemath.js';

const DRAW_AFTER_MS = 700;

const thumbs = {
  open: false,
  /** One entry per page: { el, img, url }. */
  items: [],
  /** The thumbnails on or near the screen. */
  seen: new Set(),
  observer: null,
  timer: 0,
  /** The page marked as the one on show in the editor. */
  current: -1,
  /** A jump scrolls the pages itself: that scroll marks no page. */
  jumped: null,
  frame: 0,
};

const active = () => thumbs.open && editorMode() === 'pages';

function makeThumb(i) {
  const img = h('img', { class: 'thumb-img', alt: '', draggable: 'false' });
  const sheet = h('div', { class: 'thumb-sheet' }, img);
  const el = h(
    'div',
    { class: 'thumb', role: 'option', 'data-page': String(i), 'aria-label': `Page ${i + 1}`, 'aria-selected': 'false', tabindex: '-1', onclick: () => jump(i) },
    sheet,
    h('div', { class: 'thumb-number', 'aria-hidden': 'true' }, String(i + 1)),
  );
  return { el, sheet, img, url: null };
}

/** One thumbnail per page, at the pages' shapes, with fresh pictures. */
function draw() {
  window.clearTimeout(thumbs.timer);
  thumbs.timer = 0;
  if (!active()) return;
  const sizes = pagesView.sizes();
  while (thumbs.items.length > sizes.length) {
    const { el } = thumbs.items.pop();
    thumbs.observer.unobserve(el);
    thumbs.seen.delete(thumbs.items.length);
    el.remove();
  }
  sizes.forEach((size, i) => {
    let item = thumbs.items[i];
    if (!item) {
      item = makeThumb(i);
      thumbs.items.push(item);
      $('thumb-list').append(item.el);
      thumbs.observer.observe(item.el);
    }
    const { width, height } = thumbSize(size);
    item.sheet.style.width = `${width}px`;
    item.sheet.style.height = `${height}px`;
  });
  $('thumbs-count').textContent = String(sizes.length);
  mark(pagesView.shown());
  paint();
}

/** Puts the pages' pictures on the thumbnails on screen, and asks for the
 * ones that are missing or old. */
function paint() {
  if (!active() || thumbs.timer) return;
  const seen = [...thumbs.seen].sort((a, b) => a - b);
  for (const i of seen) {
    const item = thumbs.items[i];
    const url = pagesView.picture(i);
    if (!item || item.url === url) continue;
    item.url = url;
    if (url) item.img.src = url;
    else item.img.removeAttribute('src');
  }
  pagesView.want(seen);
}

function drawLater() {
  if (!thumbs.open) return;
  window.clearTimeout(thumbs.timer);
  thumbs.timer = window.setTimeout(draw, DRAW_AFTER_MS);
}

/** Marks page `i` as the one on show, and keeps its thumbnail in view. */
function mark(i) {
  const now = thumbs.items[i];
  if (!now) return;
  thumbs.current = i;
  for (const item of thumbs.items) {
    const on = item === now;
    if (on === (item.el.tabIndex === 0)) continue;
    item.el.tabIndex = on ? 0 : -1;
    item.el.setAttribute('aria-selected', String(on));
    if (on) item.el.scrollIntoView({ block: 'nearest' });
  }
}

const scrollPlace = () => `${$('page-editor').scrollTop} ${$('page-editor').scrollLeft}`;

function jump(i) {
  if (!thumbs.items[i]) return;
  thumbs.jumped = pagesView.go(i) ? scrollPlace() : null;
  mark(i);
  thumbs.items[i].el.focus({ preventScroll: true });
}

function onScroll() {
  if (!active() || thumbs.frame) return;
  thumbs.frame = window.requestAnimationFrame(() => {
    thumbs.frame = 0;
    // A jump marked its page itself; a scroll that went on from there,
    // even in the same frame, marks the page it shows.
    if (thumbs.jumped !== scrollPlace()) mark(pagesView.shown());
    thumbs.jumped = null;
  });
}

function onKey(e) {
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  if (e.key === 'Escape') {
    focusDocument();
    return;
  }
  const to = thumbStep(e.key, thumbs.current, thumbs.items.length);
  if (to === null) return;
  e.preventDefault();
  jump(to);
}

function setOpen(open) {
  // Only the pages have thumbnails: the panel brings them up.
  if (open && editorMode() !== 'pages') setEditorMode('pages');
  thumbs.open = open;
  follow();
}

/** Shows the panel while it is open and the pages are on show. */
function follow() {
  const on = active();
  show($('page-thumbs'), on);
  $('btn-thumbs').classList.toggle('btn-active', on);
  $('btn-thumbs').setAttribute('aria-pressed', String(on));
  if (on) draw();
  else window.clearTimeout(thumbs.timer);
}

export function initThumbs() {
  thumbs.observer = new IntersectionObserver(
    (entries) => {
      for (const en of entries) {
        const i = Number(en.target.dataset.page);
        if (en.isIntersecting) thumbs.seen.add(i);
        else thumbs.seen.delete(i);
      }
      paint();
    },
    { root: $('thumb-list'), rootMargin: '300px 0px' },
  );
  $('btn-thumbs').addEventListener('click', () => setOpen(!active()));
  $('thumbs-close').addEventListener('click', () => {
    setOpen(false);
    focusDocument();
  });
  $('thumb-list').addEventListener('keydown', onKey);
  $('page-editor').addEventListener('scroll', onScroll, { passive: true });
  on('page-count', drawLater);
  on('page-pictures', paint);
  on('editor-mode', follow);
}
