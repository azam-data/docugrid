// The ruler over the page the caret is on (Phase WP): the indents and tab
// stops of the paragraph at the caret. A click on the ruler adds a stop of
// the kind its button shows; a stop can be dragged along it, or off it to
// take it away; a double-click on a stop opens the Paragraph window.
import { $, h, show } from './dom.js';
import { pagesRuler, pagesText } from './pageedit.js';
import { changeFormat, isRtl, openParagraph, spacedBlock } from './paragraph.js';
import { addTab, moveTab, removeTab, rulerPlace, tabAligns } from './paragraphmodel.js';
import { on, store } from './store.js';
import { askWriting } from './writing.js';

const PT_PER_MM = 72 / 25.4;
/** How far off the ruler a dragged stop is taken away, in px. */
const OFF_PX = 24;
const KINDS = ['start', 'center', 'end', 'decimal'];

/** What a stop of each kind looks like, by the text's direction. */
const mark = (align, rtl) => ({ start: rtl ? '┘' : '└', center: '┴', end: rtl ? '└' : '┘', decimal: '┴·' })[align];

const ruler = {
  /** View > Ruler, kept with the user's writing settings. */
  on: true,
  el: null,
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

/** The left and right margins of the caret's page `page`, in mm, or
 * null. */
function textArea(page) {
  const section = pagesText.section();
  const look = section && store.state?.page_looks?.[section.master_page];
  if (!look) return null;
  const m = look.margins;
  // An even page of margins that mirror has them the other way round.
  const [left, right] = look.mirror_margins && page % 2 === 1 ? [m.right, m.left] : [m.left, m.right];
  return [left, right];
}

function later() {
  clearTimeout(ruler.timer);
  ruler.timer = setTimeout(draw, 150);
}

async function draw() {
  const at = ruler.on ? pagesRuler.caretPage() : null;
  const node = at ? await spacedBlock() : null;
  if (!at || !node) {
    if (ruler.el) show(ruler.el, false);
    return;
  }
  const area = textArea(at.page);
  if (!area) return;
  const [left, right] = area;
  const widthMm = at.w / PT_PER_MM - left - right;
  const px = (mm) => mm * PT_PER_MM * at.scale;
  const rtl = isRtl(node.attrs);
  const format = node.attrs.format;
  ruler.block = { format, rtl, para: node.type.name === 'paragraph' };
  if (!ruler.el) ruler.el = build();
  const el = ruler.el;
  if (el.parentNode !== at.el) at.el.append(el);
  Object.assign(el.style, { left: `${px(left)}px`, width: `${px(widthMm)}px` });
  el.dataset.mm = String(widthMm);
  el.dataset.pxPerMm = String(px(1));
  const scaleEl = el.querySelector('.ruler-scale');
  scaleEl.replaceChildren();
  // `x` mm from the column's start, as px from the ruler's left.
  const from = (mm) => `${px(rtl ? widthMm - mm : mm)}px`;
  for (let mm = 0; mm <= widthMm; mm += 5) {
    const big = mm % 10 === 0;
    scaleEl.append(h('span', { class: big ? 'ruler-tick big' : 'ruler-tick', style: `left: ${from(mm)}` }, big && mm ? String(mm / 10) : ''));
  }
  const f = format ?? {};
  const start = (f.indent_start_tenths_mm ?? 0) / 10;
  const first = start + Math.max(0, f.first_line_tenths_mm ?? 0) / 10;
  const hang = start + Math.max(0, -(f.first_line_tenths_mm ?? 0)) / 10;
  const end = widthMm - (f.indent_end_tenths_mm ?? 0) / 10;
  scaleEl.append(
    h('span', { class: 'ruler-indent top', style: `left: ${from(first)}`, title: 'First line' }, '▽'),
    h('span', { class: 'ruler-indent', style: `left: ${from(hang)}`, title: 'Indent' }, '△'),
    h('span', { class: 'ruler-indent', style: `left: ${from(end)}`, title: 'Indent at the other side' }, '△'),
  );
  for (const t of ruler.block.para ? (f.tabs ?? []) : []) {
    const align = t.align ?? 'start';
    const words = tabAligns(rtl).find(([v]) => v === align)[1];
    scaleEl.append(
      h(
        'span',
        { class: 'ruler-tab', style: `left: ${from(t.at_tenths_mm / 10)}`, dataset: { at: t.at_tenths_mm }, title: `${words} tab stop, ${t.at_tenths_mm / 10} mm. Drag it, or off the ruler to take it away.` },
        mark(align, rtl),
      ),
    );
  }
  el.querySelector('.ruler-kind').textContent = mark(ruler.kind, rtl);
  show(el, true);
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
  const el = h('div', { class: 'dg-ruler hidden', role: 'toolbar', 'aria-label': 'Ruler' }, kind, scale);
  scale.addEventListener('mousedown', onDown);
  scale.addEventListener('dblclick', (e) => {
    e.stopPropagation();
    if (e.target.closest('.ruler-tab')) openParagraph();
  });
  for (const type of ['mouseup', 'click']) el.addEventListener(type, (e) => e.stopPropagation());
  return el;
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
    const at = rulerPlace(mmAt(e.clientX));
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
    window.removeEventListener('mouseup', up);
    if (e.detail > 1) return;
    if (Math.abs(ev.clientY - y) > OFF_PX) changeFormat((f) => removeTab(f, from));
    else if (Math.abs(ev.clientX - e.clientX) > 2) changeFormat((f) => moveTab(f, from, rulerPlace(mmAt(ev.clientX))));
  };
  window.addEventListener('mousemove', move);
  window.addEventListener('mouseup', up);
}

export function initRuler() {
  const button = $('btn-view-ruler');
  button.setAttribute('aria-pressed', String(ruler.on));
  button.addEventListener('click', () => askWriting('set_writing_settings', { ruler: !ruler.on }));
  on('writing-settings', takeSettings);
  for (const event of ['caret-drawn', 'theme-changed', 'editor-mode']) on(event, later);
}
