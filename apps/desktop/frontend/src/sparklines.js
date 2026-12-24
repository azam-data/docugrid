// Sparklines (Phase 11 part 7): small charts in a line of text, drawn by the
// app core from Calc. This file has their pictures in the classic editor
// and the window to add or change one; the pages show them as printed.
import { $, h, fill, svgUrl } from './dom.js';
import { on, store } from './store.js';
import { call } from './ipc.js';
import { dialog } from './calc.js';
import { columnList } from './columnlist.js';
import { toAst, toAttrs, DEFAULT_COLOR } from './sparklinemodel.js';

const views = new Set(); // { spark, key, el } of those in the editor
const pictures = new Map(); // key -> picture address, null when broken
let timer = 0;
let latest = 0;

/** A sparkline's element in the classic editor; `edit` runs on a click. */
export function sparklineView(attrs, edit) {
  const spark = toAst(attrs);
  const el = h('span', { class: 'inline-sparkline', title: `Sparkline of ${attrs.reference} (click to edit)` });
  const v = { spark, key: JSON.stringify(spark), el };
  views.add(v);
  if (pictures.has(v.key)) paint(v);
  else drawSoon();
  el.addEventListener('mousedown', (e) => {
    e.preventDefault();
    edit();
  });
  return { dom: el, ignoreMutation: () => true, destroy: () => views.delete(v) };
}

function paint({ key, el }) {
  const url = pictures.get(key);
  el.classList.toggle('broken', url === null);
  fill(el, url === null ? '#REF!' : url ? h('img', { src: url, alt: '' }) : '…');
}

function drawSoon() {
  window.clearTimeout(timer);
  timer = window.setTimeout(drawAll, 50);
}

/** Draws every sparkline in the editor again, in one request. */
async function drawAll() {
  latest += 1;
  const mine = latest;
  const wanted = [...new Map([...views].map((v) => [v.key, v.spark]))];
  const r = wanted.length ? await call('draw_sparklines', { sparklines: wanted.map(([, spark]) => spark) }) : { kind: 'sparklines', svgs: [] };
  if (r.kind !== 'sparklines' || mine !== latest) return;
  const old = [...pictures.values()];
  pictures.clear();
  wanted.forEach(([key], i) => pictures.set(key, r.svgs[i] && svgUrl(r.svgs[i])));
  views.forEach(paint);
  old.forEach((url) => url && URL.revokeObjectURL(url));
}

on('calc-changed', drawSoon);
on('document-loaded', drawSoon);

/** The window to add a sparkline, or change the one with `attrs`. `done`
 * gets the attributes of the node to put in. */
export async function openSparkline(attrs, done) {
  const overview = await call('calc_overview');
  if (overview.kind === 'calc_overview') store.overview = overview;
  const start = attrs || { reference: '', style: 'line', color: null };
  const preview = h('div', { id: 'spark-preview', class: 'spark-preview', 'aria-live': 'polite' });
  const values = () => toAttrs({ reference: $('cd-reference').value, style: $('cd-style').value, color: $('cd-color').value });
  let shown = 0;
  /** Shows how it will look; true when it can be drawn. */
  const check = async () => {
    shown += 1;
    const mine = shown;
    const now = values();
    const r = now.reference ? await call('draw_sparklines', { sparklines: [toAst(now)] }) : null;
    const svg = r?.kind === 'sparklines' ? r.svgs[0] : null;
    if (mine === shown) {
      preview.classList.toggle('error', Boolean(now.reference) && !svg);
      if (svg) fill(preview, h('img', { src: svgUrl(svg), alt: 'Preview', onload: (e) => URL.revokeObjectURL(e.target.src) }));
      else fill(preview, r?.message || (now.reference ? 'This is not one row or column with at least two numbers.' : 'Pick a column, or type a range such as Summary!B2:M2.'));
    }
    return Boolean(svg);
  };
  const pick = (reference) => {
    $('cd-reference').value = reference;
    check();
  };
  dialog(
    attrs ? 'Change sparkline' : 'Sparkline',
    h('div', null, h('p', null, 'A small chart in the line of text. It follows its numbers in Calc.'), preview, h('div', { class: 'picker-list' }, columnList(store.overview?.tables || [], pick))),
    [
      { id: 'reference', label: 'Numbers', value: start.reference },
      { id: 'style', label: 'Shape', type: 'select', value: start.style, options: [['line', 'Line'], ['bars', 'Bars']] },
      { id: 'color', label: 'Colour', type: 'color', value: (start.color || DEFAULT_COLOR).toLowerCase() },
    ],
    attrs ? 'Change' : 'Insert',
    async () => {
      if (!(await check())) return false;
      done(values());
      return true;
    },
  );
  let typing = 0;
  $('cd-reference').oninput = () => {
    window.clearTimeout(typing);
    typing = window.setTimeout(check, 250);
  };
  $('cd-style').onchange = check;
  $('cd-color').onchange = check;
  check();
}
