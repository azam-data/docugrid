// Hidden marks (Phase 11 part 6, Ctrl+Shift+8): shows what does not print,
// a dot for each space, ¶ where a paragraph ends, ↵ where a line is broken,
// and the page and column breaks. Only for what is on screen, and only once
// typing pauses.
//
// On the pages the app core says where they are (`live_hidden`); in the
// classic editor the paragraph ends come from app.css (`show-hidden`) and
// its breaks always show, so only spaces and line breaks are looked up.
import { $ } from './dom.js';
import { on } from './store.js';
import { call } from './ipc.js';
import { blocksOnScreen, reportHidden } from './editor.js';
import { editorMode, focusDocument, pagesHidden } from './pageedit.js';

const AFTER_MS = 150;

const hidden = { on: false, timer: 0, seq: 0 };

const SVG = 'http://www.w3.org/2000/svg';
const svg = (tag, attrs, text = '') => {
  const el = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(attrs)) el.setAttribute(name, String(value));
  el.textContent = text;
  return el;
};

const LABELS = { page_break: 'Page break', column_break: 'Column break' };
const SIGNS = { paragraph: '¶', line: '↵' };

/** How long the line of a column break is drawn (points). */
const COLUMN_BREAK = 90;

/** The drawing of one page's `marks`, in points on a page `w` by `h`. */
function drawing(marks, w, h) {
  const root = svg('svg', { viewBox: `0 0 ${w} ${h}` });
  // One path for all the spaces: a page can have hundreds.
  const dots = { space: '', fixed_space: '' };
  for (const { kind, x, top, bottom, rtl } of marks) {
    const size = (bottom - top) / 1.2;
    // The baseline, and half the height of a small letter above it.
    const base = top + 0.9 * size;
    if (kind in dots) dots[kind] += `M${x} ${base - 0.25 * size}h0`;
    else if (kind in SIGNS) root.append(svg('text', { x: x + (rtl ? -1 : 1), y: base, 'font-size': size * 0.9, 'text-anchor': rtl ? 'end' : 'start' }, SIGNS[kind]));
    else {
      const y = (top + bottom) / 2;
      // A page break goes from margin to margin.
      const long = kind === 'page_break' ? w - 2 * x : COLUMN_BREAK;
      root.append(
        svg('path', { class: 'hidden-break', d: `M${x} ${y}h${long}` }),
        svg('text', { class: 'hidden-label', x: x + long / 2, y: y + 2.5, 'font-size': 8, 'text-anchor': 'middle' }, LABELS[kind]),
      );
    }
  }
  if (dots.space) root.append(svg('path', { class: 'hidden-space', d: dots.space }));
  if (dots.fixed_space) root.append(svg('path', { class: 'hidden-space fixed', d: dots.fixed_space }));
  return root;
}

async function showPages(seq) {
  const r = await call('live_hidden', { pages: pagesHidden.pages() });
  // No layout yet: the next one asks again.
  if (seq === hidden.seq && r.kind === 'live_hidden') pagesHidden.draw(r.marks, drawing);
}

/** Shows (or takes off) the marks once nothing has changed for a moment. */
function showSoon(delay = AFTER_MS) {
  window.clearTimeout(hidden.timer);
  hidden.seq += 1;
  const { seq } = hidden;
  if (!hidden.on) return;
  hidden.timer = window.setTimeout(() => (editorMode() === 'pages' ? showPages(seq) : reportHidden.mark(blocksOnScreen())), delay);
}

export function toggleHidden() {
  hidden.on = !hidden.on;
  $('fmt-hidden').classList.toggle('btn-active', hidden.on);
  $('fmt-hidden').setAttribute('aria-pressed', String(hidden.on));
  $('classic-editor').classList.toggle('show-hidden', hidden.on);
  if (!hidden.on) {
    pagesHidden.draw([], drawing);
    reportHidden.mark([]);
  }
  showSoon(0);
  focusDocument();
}

export function initHidden() {
  $('fmt-hidden').addEventListener('mousedown', (e) => e.preventDefault());
  $('fmt-hidden').addEventListener('click', toggleHidden);
  for (const event of ['page-count', 'pages-on-screen', 'document-changed', 'editor-mode']) on(event, () => showSoon());
  $('classic-editor').addEventListener('scroll', () => showSoon());
}
