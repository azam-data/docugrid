// The lists of a free-layout page's frames (Phase 14), beside the pages
// while one is in use: Layers, from the front to the back of the page, and
// Reading order, in which the section is read aloud and exported. They say
// where the two disagree and what doesn't fit its frame.
import { $, h, fill, show } from './dom.js';
import { on } from './store.js';
import { frames } from './canvasedit.js';
import { blocksOf, kindOf } from './canvasdoc.js';
import { chainOf, clashes, headOf, KINDS, readingOrder } from './canvasmodel.js';
import { shortText } from './outlinemodel.js';
import { liveText } from './trackmodel.js';

const ICONS = { text: 'T', image: '▣', chart: '▥', table: '▦', equation: '∑', rectangle: '▬', rounded_rectangle: '▢', ellipse: '◯', line: '╱' };
/** How long the pages rest before what is cut off is looked for. */
const LOOK_MS = 400;

const lists = {
  /** Hidden by the user until they ask for them again. */
  closed: false,
  timer: 0,
  /** The frames whose content is cut off, by id, as last looked for. */
  cut: new Set(),
};

/** What frame `f` is called: its first words (of linked frames, those of the
 * first), or what it shows. */
function nameOf(section, f) {
  const kind = kindOf(section, f);
  const { head } = headOf(section.canvas, f);
  const words = head.content.type === 'blocks' ? shortText(blocksOf(section, head).map(({ node }) => node.attrs.alt || liveText(node)).join(' ').trim(), 28) : '';
  return words || (kind === 'text' ? 'Empty text frame' : KINDS[kind].label);
}

/** Which of its linked frames `f` is, or null. */
function partOf(section, f) {
  const chain = chainOf(section.canvas, f);
  return chain.length > 1 ? `${chain.findIndex((c) => c.frame === f) + 1} of ${chain.length}` : null;
}

/** The pages that the text of `f` is on, for a section with several. */
function pagesOf(section, f) {
  const chain = chainOf(section.canvas, f);
  const [first, last] = [chain[0].page + 1, chain.at(-1).page + 1];
  return first === last ? `p. ${first}` : `p. ${first}–${last}`;
}

function mover(label, title, run, off) {
  const b = h('button', { type: 'button', class: 'btn-subtle btn-xs', 'aria-label': title, title, disabled: off, onclick: run }, label);
  b.addEventListener('mousedown', (e) => e.preventDefault());
  return b;
}

/** One frame's row; `up` and `down` move it, or are null at the ends. */
function row(now, f, { up, down, upTip, downTip, part = null, extra = null, marks = [] }) {
  const name = nameOf(now.section, f);
  return h(
    'li',
    { class: `frame-row${f === now.frame ? ' in-use' : ''}`, 'data-frame': f.id },
    h('button', { type: 'button', class: 'frame-name', 'aria-current': f === now.frame ? 'true' : null, onclick: () => frames.select(f.id) }, h('span', { class: 'frame-icon', 'aria-hidden': 'true' }, ICONS[kindOf(now.section, f)]), h('span', { class: 'frame-words' }, name), part && h('span', { class: 'muted frame-page', title: 'Its place among the linked frames that share this text' }, part), marks.map((m) => h('span', { class: 'frame-mark', title: m, 'aria-label': m }, '⚠'))),
    extra,
    mover('▲', `${name}: ${upTip}`, up, !up),
    mover('▼', `${name}: ${downTip}`, down, !down),
  );
}

function layerRows(now, clashing) {
  const front = [...now.frames].reverse();
  return front.map((f, i) =>
    row(now, f, {
      up: i > 0 && (() => frames.layer('forward', f.id)),
      part: partOf(now.section, f),
      down: i < front.length - 1 && (() => frames.layer('backward', f.id)),
      upTip: 'one layer forward',
      downTip: 'one layer back',
      extra: mover(f.locked ? '🔒' : '🔓', f.locked ? 'Locked. Press to unlock' : 'Lock: keep it from being moved, resized or deleted', () => frames.lock(f.id)),
      marks: [...(clashing.has(f.id) ? ['Its layer and its place in the reading order disagree'] : []), ...(lists.cut.has(f.id) ? ['Not all of it fits in the frame'] : [])],
    }),
  );
}

function readingRows(now) {
  const { canvas, ids } = now.section;
  const order = readingOrder(canvas, ids);
  const pages = canvas.pages.length > 1;
  return order.map(({ frame: f }, i) =>
    row(now, f, {
      up: i > 0 && (() => frames.reading(-1, f.id)),
      down: i < order.length - 1 && (() => frames.reading(1, f.id)),
      upTip: 'read earlier',
      downTip: 'read later',
      extra: pages ? h('span', { class: 'muted frame-page' }, pagesOf(now.section, f)) : null,
    }),
  );
}

/** What is wrong on the page, in words. */
function warnings(now, found) {
  const name = (id) => `“${nameOf(now.section, now.frames.find((f) => f.id === id))}”`;
  const out = found.map(({ under, over }) => `${name(under)} is drawn under ${name(over)}, whatever the layers say, because text is drawn in its reading order. Move one of them in the layers or the reading order until both agree, or apart on the page.`);
  for (const f of now.frames) if (lists.cut.has(f.id)) out.push(`Not all of ${name(f.id)} fits in its frame: what is below the frame’s edge is cut off. Make it larger, press Frame › Fit height, or let the text go on in another frame with Frame › Link.`);
  return out;
}

function draw() {
  const now = frames.now();
  const open = Boolean(now) && !lists.closed;
  show($('frames-panel'), open);
  $('frame-lists').classList.toggle('btn-active', open);
  $('frame-lists').setAttribute('aria-pressed', String(open));
  if (!open) return;
  const found = clashes(now.frames, now.section.ids, now.section.canvas);
  const clashing = new Set(found.flatMap(({ under, over }) => [under, over]));
  const notes = warnings(now, found);
  // The keyboard stays on the button it was on (the rows are made again).
  const { activeElement: on_ } = document;
  const at = $('frames-panel').contains(on_) && on_.closest('.frame-row') && { list: on_.closest('ul').id, frame: on_.closest('.frame-row').dataset.frame, i: [...on_.closest('.frame-row').querySelectorAll('button')].indexOf(on_) };
  fill($('frames-layers'), now.frames.length ? layerRows(now, clashing) : h('li', { class: 'muted' }, 'Nothing here yet. Pick what to draw on the Frame tab, then drag on the page.'));
  fill($('frames-reading'), readingRows(now));
  show($('frames-warnings'), notes.length > 0);
  fill($('frames-warnings'), notes.map((n) => h('p', null, n)));
  if (at) document.querySelector(`#${at.list} [data-frame="${at.frame}"]`)?.querySelectorAll('button')[at.i]?.focus();
}

/** Looks for content that is cut off, once the pages have rested. */
function lookSoon() {
  window.clearTimeout(lists.timer);
  if (!frames.now() || lists.closed) return;
  lists.timer = window.setTimeout(async () => {
    const cut = await frames.cutOff();
    const same = cut.size === lists.cut.size && [...cut].every((id) => lists.cut.has(id));
    lists.cut = cut;
    if (!same) draw();
  }, LOOK_MS);
}

/** Shows the lists, or hides them. */
export function showLists(open = lists.closed) {
  lists.closed = !open;
  draw();
  lookSoon();
}

export function initFrameLists() {
  $('frames-close').addEventListener('click', () => showLists(false));
  for (const event of ['frame-changed', 'editor-mode', 'final-text']) on(event, draw);
  for (const event of ['pages-laid', 'frame-changed']) on(event, lookSoon);
}
