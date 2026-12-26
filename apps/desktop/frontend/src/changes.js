// How tracked changes look (Phase TC): each author has a colour, given by
// the app core with the state. The text itself has them already, on the
// pages (typeset so) and in the classic editor (app.css, with the colours
// set here). This draws the rest on the pages, for what is on screen and
// once typing pauses: a bar beside each block with a change in it, the ends
// of paragraphs and the breaks that were put in or taken out, and a frame
// round a table, picture or other block that was.
import { on, store } from './store.js';
import { call } from './ipc.js';
import { pageDrawing, svg } from './dom.js';
import { editorMode, pagesChanges, pagesHidden } from './pageedit.js';
import { barColor, changeSaid, signLabel } from './changesmodel.js';

const AFTER_MS = 150;
/** How far left of its column a block's bar is, and a frame from what it is
 * round (points). */
const BAR = 9;
const FRAME = 4;

const changes = { timer: 0, seq: 0, sheet: null, authors: '' };

const authors = () => store.state?.change_authors || [];
/** Grey for several people's. */
const colorOf = (name) => authors().find((a) => a.name === name)?.color || '#6B7280';

/** The frame round a block put in or taken out whole; what was taken out is
 * faded. One that the layout gives no width (an equation, a contents list)
 * goes from margin to margin. */
function frame({ left, top, right, bottom, whole }, w) {
  const end = right > left ? right : w - left;
  const box = { x: left - FRAME, y: top - FRAME, width: end - left + 2 * FRAME, height: bottom - top + 2 * FRAME };
  return svg('rect', { ...box, class: `change-frame ${whole.kind}`, stroke: colorOf(whole.author) });
}

function bar({ edge, top, bottom, changes: list }) {
  const el = svg('rect', { class: 'change-bar', x: edge - BAR, y: top, width: 1.5, height: Math.max(bottom - top, 6), fill: colorOf(barColor(list)) });
  el.append(svg('title', {}, list.map((c) => changeSaid(c, new Date())).join('\n')));
  return el;
}

/** An end of a paragraph (¶) or a break, underlined or struck through. */
function sign({ at: { kind, x, top, bottom, rtl }, change }, w) {
  const size = (bottom - top) / 1.2;
  const fill = colorOf(change.author);
  const text = { fill, class: `change-sign ${change.kind}` };
  if (kind === 'paragraph') return [svg('text', { ...text, x: x + (rtl ? -1 : 1), y: top + 0.9 * size, 'font-size': size * 0.9, 'text-anchor': rtl ? 'end' : 'start' }, '¶')];
  const y = (top + bottom) / 2;
  const long = kind === 'page_break' ? w - 2 * x : 90;
  return [
    svg('path', { class: 'change-break', stroke: fill, d: `M${x} ${y}h${long}` }),
    svg('text', { ...text, class: `${text.class} label`, x: x + long / 2, y: y + 2.5, 'font-size': 8, 'text-anchor': 'middle' }, signLabel(kind)),
  ];
}

/** The drawing of one page's `marks`: blocks, and signs (with their `at`). */
function drawing(marks, w, h) {
  const root = pageDrawing(w, h);
  for (const m of marks) {
    if (m.at) root.append(...sign(m, w));
    else {
      if (m.whole) root.append(frame(m, w));
      root.append(bar(m));
    }
  }
  return root;
}

async function show(seq) {
  const r = await call('live_changes', { pages: pagesHidden.pages() });
  // No layout yet: the next one asks again.
  if (seq !== changes.seq || r.kind !== 'live_changes') return;
  pagesChanges.draw([...r.blocks, ...r.signs.map((s) => ({ ...s, page: s.at.page }))], drawing);
}

function showSoon() {
  window.clearTimeout(changes.timer);
  changes.seq += 1;
  const { seq } = changes;
  if (editorMode() !== 'pages') return;
  if (!authors().length) pagesChanges.draw([], drawing);
  else changes.timer = window.setTimeout(() => show(seq), AFTER_MS);
}

/** Gives the authors their colours in the classic editor: `--by` where
 * something says whose it is (`data-by`). */
function setColors() {
  const now = JSON.stringify(authors());
  if (now === changes.authors) return;
  changes.authors = now;
  if (!changes.sheet) {
    changes.sheet = new CSSStyleSheet();
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, changes.sheet];
  }
  changes.sheet.replaceSync(authors().map(({ name, color }) => `.pm-editor [data-by="${CSS.escape(name)}"] { --by: ${color}; }`).join('\n'));
}

export function initChanges() {
  on('state', setColors);
  for (const event of ['page-count', 'pages-on-screen', 'document-changed', 'editor-mode']) on(event, showSoon);
}
