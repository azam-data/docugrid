// The rulers of the page the caret is on (Phase WP). The one over it has
// the indents and tab stops of the paragraph at the caret: a click adds a
// stop of the kind its button shows; a stop can be dragged along it, or off
// it to take it away; a double-click on a stop opens the Paragraph window.
// On it and on the one at the left, the page's margins are shaded, and
// their edges can be dragged.
import { $, h, show } from './dom.js';
import { pagesRuler, pagesText } from './pageedit.js';
import { sendSetup } from './pagesetup.js';
import { draggedMargin, marginKey } from './pagesetupmodel.js';
import { shownFormat } from './ownstylesmodel.js';
import { changeFormat, isRtl, openParagraph, spacedBlock } from './paragraph.js';
import { addTab, moveTab, removeTab, rulerPlace, tabAligns } from './paragraphmodel.js';
import { on, store } from './store.js';
import { rulerUnit } from './units.js';
import { lengthText, rulerMarks } from './unitsmodel.js';
import { askWriting } from './writing.js';

const PT_PER_MM = 72 / 25.4;
/** How far off the ruler a dragged stop is taken away, in px. */
const OFF_PX = 24;
/** The page's corner that both rulers leave free, in px. */
const CORNER_PX = 22;
/** What differs between the ruler over the page and the one at its left. */
const ACROSS = { from: 'left', size: 'width', client: 'clientX', sides: ['left', 'right'], pageSize: (page) => page.w };
const DOWN = { from: 'top', size: 'height', client: 'clientY', sides: ['top', 'bottom'], pageSize: (page) => page.h };
const KINDS = ['start', 'center', 'end', 'decimal'];

/** What a stop of each kind looks like, by the text's direction. */
const mark = (align, rtl) => ({ start: rtl ? '┘' : '└', center: '┴', end: rtl ? '└' : '┘', decimal: '┴·' })[align];

const ruler = {
  /** View > Ruler, kept with the user's writing settings. */
  on: true,
  el: null,
  /** The one at the left. */
  side: null,
  /** What they show: `{ look, master, page, margins, pxPerMm }`. */
  at: null,
  dragging: false,
  kind: 'start',
  timer: 0,
  /** The block the ruler shows, as `{ format, rtl, para }`. */
  block: null,
};

function takeSettings(settings) {
  if (settings.ruler === ruler.on) return;
  ruler.on = settings.ruler;
  $('btn-view-ruler').setAttribute('aria-pressed', String(ruler.on));
  later();
}

/** The Master Page look of the section the caret is in. */
function pageLook() {
  const section = pagesText.section();
  const look = section && store.state?.page_looks?.[section.master_page];
  return look ? { look, master: section.master_page } : null;
}

/** The margins of `look` on page `page`, in mm, as laid out. */
function marginsOn(look, page) {
  const m = look.margins;
  // An even page of margins that mirror has them the other way round.
  return look.mirror_margins && page % 2 === 1 ? { ...m, left: m.right, right: m.left } : m;
}

function later() {
  clearTimeout(ruler.timer);
  ruler.timer = setTimeout(draw, 150);
}

function hide(...rulers) {
  for (const el of rulers) if (el) show(el, false);
}

async function draw() {
  if (ruler.dragging) return;
  const at = ruler.on ? pagesRuler.caretPage() : null;
  const page = at && pageLook();
  if (!page) {
    hide(ruler.el, ruler.side);
    return;
  }
  const margins = marginsOn(page.look, at.page);
  ruler.at = { ...page, page: at, margins, pxPerMm: PT_PER_MM * at.scale };
  if (!ruler.side) ruler.side = h('div', { class: 'dg-ruler down hidden', 'aria-label': 'Ruler at the side' }, h('div', { class: 'ruler-scale' }), edges(DOWN));
  layOut(ruler.side, DOWN);
  const node = await spacedBlock();
  if (node) drawParagraph(node);
  else hide(ruler.el);
}

/** Puts ruler `el` along the text of the caret's page, with its marks and
 * the margins beside it; the text's length in mm. */
function layOut(el, axis) {
  const { page, margins, look, pxPerMm } = ruler.at;
  const [first, last] = axis.sides;
  const length = axis.pageSize(page) / PT_PER_MM - margins[first] - margins[last];
  const place = (part, from, size) => Object.assign(part.style, { [axis.from]: `${from}px`, [axis.size]: `${Math.max(0, size)}px` });
  if (el.parentNode !== page.el) page.el.append(el);
  place(el, margins[first] * pxPerMm, length * pxPerMm);
  el.dataset.mm = String(length);
  el.dataset.pxPerMm = String(pxPerMm);
  const [before, after] = el.querySelectorAll('.ruler-margin');
  const start = margins[first] * pxPerMm - CORNER_PX;
  place(before, -start, start);
  place(after, length * pxPerMm, margins[last] * pxPerMm);
  const unit = rulerUnit();
  for (const edge of el.querySelectorAll('.ruler-edge')) {
    const { side } = edge.dataset;
    const size = look.setup.margins[marginKey(look.setup, side, page.page)];
    if (side === last) edge.style[axis.from] = `${length * pxPerMm}px`;
    edge.title = `The page’s ${side} margin, ${lengthText(size, unit)}. Drag it to change it in every section on ${look.label}.`;
  }
  // Right-to-left text counts from the right.
  const back = axis === ACROSS && ruler.block?.rtl;
  const scale = el.querySelector('.ruler-scale');
  // The marks stay as they are when a redraw changes none of them.
  const marks = [length, unit, back, pxPerMm].join(' ');
  if (scale.dataset.marks === marks) {
    for (const part of [...scale.children]) if (!part.classList.contains('ruler-tick')) part.remove();
  } else {
    scale.dataset.marks = marks;
    scale.replaceChildren(...rulerMarks(length, unit).map(({ mm, big, label }) => h('span', { class: big ? 'ruler-tick big' : 'ruler-tick', style: { [axis.from]: `${(back ? length - mm : mm) * pxPerMm}px` } }, label)));
  }
  show(el, true);
  return length;
}

/** The ruler over the page, with the indents and stops of paragraph `node`. */
function drawParagraph(node) {
  const rtl = isRtl(node.attrs);
  const format = shownFormat(node.attrs.format, store.state?.styles);
  const f = format ?? {};
  ruler.block = { format, rtl, para: node.type.name === 'paragraph' };
  if (!ruler.el) ruler.el = build();
  const el = ruler.el;
  const width = layOut(el, ACROSS);
  const { pxPerMm, margins } = ruler.at;
  // `x` mm from the column's start, as px from the ruler's left.
  const from = (mm) => ({ left: `${(rtl ? width - mm : mm) * pxPerMm}px` });
  const start = (f.indent_start_tenths_mm ?? 0) / 10;
  const first = start + Math.max(0, f.first_line_tenths_mm ?? 0) / 10;
  const hang = start + Math.max(0, -(f.first_line_tenths_mm ?? 0)) / 10;
  const end = width - (f.indent_end_tenths_mm ?? 0) / 10;
  el.querySelector('.ruler-scale').append(
    h('span', { class: 'ruler-indent top', style: from(first), title: 'First line' }, '▽'),
    h('span', { class: 'ruler-indent', style: from(hang), title: 'Indent' }, '△'),
    h('span', { class: 'ruler-indent', style: from(end), title: 'Indent at the other side' }, '△'),
    ...(ruler.block.para ? (f.tabs ?? []) : []).map((t) => {
      const align = t.align ?? 'start';
      const words = tabAligns(rtl).find(([v]) => v === align)[1];
      const title = `${words} tab stop, ${lengthText(t.at_tenths_mm / 10, rulerUnit())}. Drag it, or off the ruler to take it away.`;
      return h('span', { class: 'ruler-tab', style: from(t.at_tenths_mm / 10), dataset: { at: t.at_tenths_mm }, title }, mark(align, rtl));
    }),
  );
  const kind = el.querySelector('.ruler-kind');
  kind.textContent = mark(ruler.kind, rtl);
  kind.style.left = `${2 - margins.left * pxPerMm}px`;
}

function build() {
  const kind = h('button', { class: 'ruler-kind', type: 'button', title: 'The kind of stop a click on the ruler adds: click to change it' });
  kind.addEventListener('mousedown', (e) => {
    e.preventDefault();
    e.stopPropagation();
    ruler.kind = KINDS[(KINDS.indexOf(ruler.kind) + 1) % KINDS.length];
    const words = tabAligns(ruler.block?.rtl)[KINDS.indexOf(ruler.kind)][1];
    kind.textContent = mark(ruler.kind, ruler.block?.rtl);
    kind.title = `A click on the ruler adds a ${words.toLowerCase()} stop: click to change it`;
  });
  const scale = h('div', { class: 'ruler-scale' });
  const el = h('div', { class: 'dg-ruler across hidden', role: 'toolbar', 'aria-label': 'Ruler' }, kind, scale, edges(ACROSS));
  scale.addEventListener('mousedown', onDown);
  scale.addEventListener('dblclick', (e) => {
    e.stopPropagation();
    if (e.target.closest('.ruler-tab')) openParagraph();
  });
  for (const type of ['mouseup', 'click']) el.addEventListener(type, (e) => e.stopPropagation());
  return el;
}

/** The two shaded margins of a ruler, and the edges that drag them. */
function edges(axis) {
  return [
    axis.sides.map(() => h('div', { class: 'ruler-margin' })),
    axis.sides.map((side) => h('div', { class: 'ruler-edge', dataset: { side }, onmousedown: (e) => dragMargin(e, axis, side) })),
  ];
}

/** Drags the margin on `side` of the page: a line shows where it goes and
 * how wide it gets. Letting go changes the Master Page, as Page setup
 * does; Escape leaves it as it was. */
function dragMargin(e, axis, side) {
  e.preventDefault();
  e.stopPropagation();
  if (e.button !== 0) return;
  const { look, master, page, margins, pxPerMm } = ruler.at;
  const { setup } = look;
  const key = marginKey(setup, side, page.page);
  const was = setup.margins[key];
  const [first] = axis.sides;
  const inward = side === first ? 1 : -1;
  const edge = side === first ? margins[side] : axis.pageSize(page) / PT_PER_MM - margins[side];
  const words = h('span');
  const guide = h('div', { class: `ruler-guide ${axis === ACROSS ? 'across' : 'down'}` }, words);
  let margin = was;
  const draw = () => {
    guide.style[axis.from] = `${(edge + inward * (margin - was)) * pxPerMm}px`;
    words.textContent = lengthText(margin, rulerUnit());
  };
  const move = (ev) => {
    const px = ev[axis.client] - e[axis.client];
    margin = Math.abs(px) < 3 ? was : draggedMargin(setup, key, (inward * px) / pxPerMm, rulerUnit());
    draw();
  };
  const stop = (ev) => {
    if (ev.type === 'keydown' && ev.key !== 'Escape') return;
    ev.stopPropagation();
    window.removeEventListener('mousemove', move);
    window.removeEventListener('mouseup', stop, true);
    window.removeEventListener('keydown', stop, true);
    guide.remove();
    ruler.dragging = false;
    if (ev.type === 'mouseup' && margin !== was) sendSetup({ master_page: master, setup: { margins: { ...setup.margins, [key]: margin } }, new_name: null, section: null });
    later();
  };
  ruler.dragging = true;
  page.el.append(guide);
  draw();
  window.addEventListener('mousemove', move);
  // Caught on its way down: the ruler keeps a release over it to itself.
  window.addEventListener('mouseup', stop, true);
  window.addEventListener('keydown', stop, true);
}

/** mm from the column's start of a point `clientX` on the ruler. */
function mmAt(clientX) {
  const box = ruler.el.querySelector('.ruler-scale').getBoundingClientRect();
  const mm = (clientX - box.left) / Number(ruler.el.dataset.pxPerMm);
  return ruler.block.rtl ? Number(ruler.el.dataset.mm) - mm : mm;
}

function onDown(e) {
  e.preventDefault();
  e.stopPropagation();
  if (!ruler.block?.para || e.button !== 0) return;
  const stop = e.target.closest('.ruler-tab');
  if (!stop) {
    if (e.target.closest('.ruler-indent')) return;
    const at = rulerPlace(mmAt(e.clientX), rulerUnit());
    changeFormat((f) => addTab(f, at, ruler.kind));
    return;
  }
  const from = Number(stop.dataset.at);
  const y = e.clientY;
  const move = (ev) => {
    stop.style.left = `${ev.clientX - ruler.el.querySelector('.ruler-scale').getBoundingClientRect().left}px`;
    stop.classList.toggle('going', Math.abs(ev.clientY - y) > OFF_PX);
  };
  const up = (ev) => {
    window.removeEventListener('mousemove', move);
    window.removeEventListener('mouseup', up, true);
    if (e.detail > 1) return;
    if (Math.abs(ev.clientY - y) > OFF_PX) changeFormat((f) => removeTab(f, from));
    else if (Math.abs(ev.clientX - e.clientX) > 2) changeFormat((f) => moveTab(f, from, rulerPlace(mmAt(ev.clientX), rulerUnit())));
  };
  window.addEventListener('mousemove', move);
  window.addEventListener('mouseup', up, true);
}

export function initRuler() {
  const button = $('btn-view-ruler');
  button.setAttribute('aria-pressed', String(ruler.on));
  button.addEventListener('click', () => askWriting('set_writing_settings', { ruler: !ruler.on }));
  on('writing-settings', takeSettings);
  for (const event of ['caret-drawn', 'theme-changed', 'editor-mode', 'units-changed']) on(event, later);
}
