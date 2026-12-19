// The Help panel: the user guide (docs/guide), offline, in a drawer that
// stays open beside the work so the steps can be followed as they are read.
//
// Opens from the ? button on the rail, from Help on every View tab, and with
// F1, which shows the page for the panel in use. Pages are plain data built
// from the guide's Markdown (src/guidepages.js); they are drawn with DOM
// calls only, and pictures load from the app's own help/img folder.
import { $, h, fill, show } from './dom.js';
import { store } from './store.js';
import { GUIDE } from './guidepages.js';

const back = [];
let current = null; // page id, or null for the contents

/** Lower-case words of a page, for search. */
const searchText = {};
function textOf(id) {
  if (!searchText[id]) {
    const p = GUIDE.pages[id];
    const parts = [p.title];
    const inl = (c) => c.map((i) => i.v).join('');
    for (const b of p.blocks) {
      if (b.c) parts.push(inl(b.c));
      if (b.items) for (const it of b.items) parts.push(inl(it));
      if (b.alt) parts.push(b.alt);
      if (b.t === 'pre') parts.push(b.v);
    }
    searchText[id] = parts.join(' ').toLowerCase();
  }
  return searchText[id];
}

/** Pages that hold every word typed, title matches first. */
export function searchGuide(query) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const hits = [];
  for (const id of Object.keys(GUIDE.pages)) {
    const text = textOf(id);
    if (!words.every((w) => text.includes(w))) continue;
    const title = GUIDE.pages[id].title.toLowerCase();
    hits.push({ id, score: words.filter((w) => title.includes(w)).length });
  }
  hits.sort((a, b) => b.score - a.score);
  return hits.map((x) => x.id);
}

function inline(pieces) {
  return pieces.map((i) => {
    switch (i.t) {
      case 'bold':
        return h('strong', null, i.v);
      case 'italic':
        return h('em', null, i.v);
      case 'code':
        return h('kbd', null, i.v);
      case 'link':
        return h('a', { href: '#', class: 'help-link', onclick: (e) => (e.preventDefault(), go(i.to)) }, i.v);
      default:
        return i.v;
    }
  });
}

function picture(b) {
  const img = h('img', { src: `help/${b.src}`, alt: b.alt, loading: 'lazy' });
  return h(
    'button',
    { class: 'help-picture', type: 'button', title: 'Show bigger', onclick: () => enlarge(b) },
    img,
  );
}

function enlarge(b) {
  const box = $('help-zoom');
  fill(box, h('img', { src: `help/${b.src}`, alt: b.alt }), h('div', { class: 'help-zoom-caption' }, b.alt));
  show(box, true);
  box.focus();
}

function block(b) {
  switch (b.t) {
    case 'h2':
      return h('h2', null, inline(b.c));
    case 'h3':
      return h('h3', null, inline(b.c));
    case 'ul':
      return h('ul', null, b.items.map((it) => h('li', null, inline(it))));
    case 'ol':
      return h('ol', null, b.items.map((it) => h('li', null, inline(it))));
    case 'tip':
      return h('div', { class: 'help-tip' }, inline(b.c));
    case 'img':
      return picture(b);
    case 'pre':
      return h('pre', { class: 'help-pre' }, b.v);
    default:
      return h('p', null, inline(b.c));
  }
}

/** The page after this one, in contents order. */
function nextPage(id) {
  const all = GUIDE.chapters.flatMap((c) => c.pages);
  const i = all.indexOf(id);
  return i >= 0 && i + 1 < all.length ? all[i + 1] : null;
}

function chapterOf(id) {
  const c = GUIDE.chapters.find((ch) => ch.pages.includes(id));
  return c ? c.title : '';
}

function drawPage(id) {
  const p = GUIDE.pages[id];
  const next = nextPage(id);
  fill(
    $('help-body'),
    h('div', { class: 'help-chapter' }, chapterOf(id)),
    h('h1', null, p.title),
    p.blocks.map(block),
    next
      ? h(
          'div',
          { class: 'help-next' },
          h('span', { class: 'muted' }, 'Next: '),
          h('a', { href: '#', class: 'help-link', onclick: (e) => (e.preventDefault(), go(next)) }, GUIDE.pages[next].title),
        )
      : null,
  );
  $('help-body').scrollTop = 0;
}

function pageLink(id) {
  return h(
    'li',
    null,
    h('a', { href: '#', class: 'help-link', onclick: (e) => (e.preventDefault(), go(id)) }, GUIDE.pages[id].title),
  );
}

function drawContents() {
  const q = $('help-search').value.trim();
  if (q) {
    const hits = searchGuide(q);
    fill(
      $('help-body'),
      h('div', { class: 'help-chapter' }, hits.length ? `${hits.length} page${hits.length === 1 ? '' : 's'} found` : 'Nothing found'),
      hits.length
        ? h('ul', { class: 'help-contents' }, hits.map(pageLink))
        : h('p', { class: 'muted' }, 'Try fewer words, or other words for the same thing.'),
    );
    return;
  }
  fill(
    $('help-body'),
    h('h1', null, 'Help'),
    h('p', { class: 'muted' }, 'Pick a page, or type in the search box. Press F1 at any time for help on the panel you are in.'),
    GUIDE.chapters.map((c) => [h('h2', null, c.title), h('ul', { class: 'help-contents' }, c.pages.map(pageLink))]),
  );
}

function draw() {
  if (current) drawPage(current);
  else drawContents();
  $('help-back').disabled = back.length === 0;
}

/** Shows a page (or the contents with null), keeping the way back. */
export function go(id) {
  if (id && !GUIDE.pages[id]) id = null;
  if (id !== current) back.push(current);
  current = id;
  if (id) $('help-search').value = '';
  draw();
}

export function openHelp(id = null) {
  show($('help-drawer'), true);
  $('rail-help').setAttribute('aria-pressed', 'true');
  if (id !== undefined && id !== current) go(id);
  else draw();
  $('help-drawer').focus();
}

export function closeHelp() {
  show($('help-drawer'), false);
  $('rail-help').setAttribute('aria-pressed', 'false');
}

/** The page for the panel in use (F1). */
export function contextPage() {
  return GUIDE.context[store.workspace] || null;
}

export function initHelp() {
  $('rail-help').addEventListener('click', () => {
    if ($('help-drawer').classList.contains('hidden')) openHelp(current);
    else closeHelp();
  });
  $('help-close').addEventListener('click', closeHelp);
  $('help-home').addEventListener('click', () => {
    // Contents means the whole list, so a search in progress is cleared.
    $('help-search').value = '';
    go(null);
  });
  $('help-back').addEventListener('click', () => {
    if (!back.length) return;
    current = back.pop();
    draw();
  });
  $('help-search').addEventListener('input', () => {
    if (current) {
      back.push(current);
      current = null;
    }
    draw();
  });
  $('help-zoom').addEventListener('click', () => show($('help-zoom'), false));
  document.addEventListener(
    'keydown',
    (e) => {
      if (e.key === 'F1' && !e.ctrlKey && !e.metaKey && !e.altKey) {
        e.preventDefault();
        openHelp(contextPage());
      } else if (e.key === 'Escape') {
        if (!$('help-zoom').classList.contains('hidden')) {
          e.stopPropagation();
          show($('help-zoom'), false);
        } else if (!$('help-drawer').classList.contains('hidden') && $('help-drawer').contains(document.activeElement)) {
          e.stopPropagation();
          closeHelp();
        }
      }
    },
    true,
  );
}
