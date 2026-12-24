// Page view (part 1): each section of the document is drawn as a page sheet
// at its Master Page's paper size and margins, with the running header and
// footer, the watermark and what the PDF prints at the top of the section
// (document title, lists). Typing stays in the sheet's body, which is the
// section's content; everything else on the sheet is drawn, not edited.
// Part 2: the page map from Rust says where the PDF breaks the pages. A long
// section stays one sheet, with a page gap (the footer of one page, the desk,
// the header of the next) drawn before the first block of each new page, and
// the headers and footers show the PDF's real page numbers.
import { assetUrl } from './assets.js';
import { h, fill } from './dom.js';
import { store } from './store.js';
import { behindBoxes, percent, runningPieces, runningEmpty, runningOf, runningPages, sheetGeometry, sheetTag, typeVars, sectionBreaks, pageNumbers } from './pagelook.js';

const sheets = new Set(); // live section views
let pageMap = null; // where the PDF breaks the pages (part 2)

/** Takes a new page map and repaints the sheets with its page numbers. */
export function setPageMap(map) {
  pageMap = map;
  for (const s of sheets) paint(s);
  schedulePageLayout();
}

export function currentPageMap() {
  return pageMap;
}

function blockIds(node) {
  const ids = [];
  node.forEach((b) => {
    if (b.attrs && b.attrs.id) ids.push(b.attrs.id);
  });
  return ids;
}

function lookFor(master) {
  const looks = (store.state && store.state.page_looks) || {};
  return looks[master] || null;
}

function masterLabel(master) {
  const m = ((store.state && store.state.master_pages) || []).find(([k]) => k === master);
  return m ? m[1] : master;
}

function slot(parts, ctx, cls) {
  return h(
    'span',
    { class: `sheet-slot ${cls}` },
    runningPieces(parts, ctx).map((p) => {
      if (p.kind === 'picture') return runningPicture(p);
      return p.kind === 'field' ? h('span', { class: 'sheet-field', title: p.tip }, p.text) : h('span', null, `${p.text} `);
    }),
  );
}

/** Shows stored picture `asset` in `img`, or takes `img` out. */
function showAsset(img, asset) {
  assetUrl(asset).then((url) => {
    if (url) img.src = url;
    else img.remove();
  });
  return img;
}

/** A picture in a header or footer, no taller than its room (`height`). */
function runningPicture({ asset, height_mm }) {
  const img = h('img', { class: 'sheet-picture', alt: '' });
  img.style.height = `min(${height_mm}mm, 100%)`;
  return showAsset(img, asset);
}

/** What the page draws behind the text, but for a watermark's words. The
 * sheet is one long page here, with an odd page's sides. */
function behind(look) {
  return behindBoxes(look).map(({ kind, asset, style }) => {
    const box = h(asset ? 'img' : 'div', { class: `sheet-look sheet-${kind}` });
    Object.assign(box.style, style);
    return asset ? showAsset(box, asset) : box;
  });
}

function running(el, r, ctx) {
  if (runningEmpty(r)) {
    el.classList.add('hidden');
    fill(el);
    return;
  }
  el.classList.remove('hidden');
  fill(el, slot(r.start, ctx, 'slot-start'), slot(r.center, ctx, 'slot-center'), slot(r.end, ctx, 'slot-end'));
}

const GENERATED = {
  table_of_contents: ['contents_title', 'Contents'],
  list_of_tables: ['tables_title', 'List of Tables'],
  list_of_figures: ['figures_title', 'List of Figures'],
};

function paint(s) {
  const { node, dom, header, footer, tag, top, mark, back } = s;
  const a = node.attrs;
  dom.dataset.section = a.id || '';
  dom.dataset.master = a.master_page;
  if (a.columns) {
    dom.dataset.columns = String(a.columns.count);
    dom.dataset.colGap = String(a.columns.gap_mm);
    if (a.columns.line) dom.dataset.colLine = '1';
    else delete dom.dataset.colLine;
  } else {
    delete dom.dataset.columns;
    delete dom.dataset.colGap;
    delete dom.dataset.colLine;
  }
  const look = lookFor(a.master_page);
  tag.textContent = sheetTag(look, masterLabel(a.master_page), a.columns);
  if (!look) {
    // Master Page missing from the theme (the export lists it as broken).
    dom.classList.add('sheet-unknown');
    for (const k of ['width', 'minHeight', 'padding']) dom.style[k] = '';
    running(header, null);
    running(footer, null);
    fill(top);
    fill(back);
    mark.classList.add('hidden');
    return;
  }
  dom.classList.remove('sheet-unknown');
  const g = sheetGeometry(look);
  dom.style.width = g.width;
  dom.style.minHeight = g.minHeight;
  dom.style.padding = g.padding;
  for (const [el, at] of [
    [header, g.header],
    [footer, g.footer],
  ]) {
    el.style.left = at.left;
    el.style.right = at.right;
    el.style.height = at.height;
  }
  // Page columns set by the Master Page itself, when the section sets none.
  if (!a.columns && look.columns > 1) dom.dataset.masterColumns = String(look.columns);
  else delete dom.dataset.masterColumns;

  const ctx = { title: (store.state && store.state.title) || '', sectionTitle: a.title, numbering: look.numbering };
  // The header is the section's first page's, the footer its last page's.
  const pages = sectionBreaks(pageMap, a.id, blockIds(node));
  const first = runningPages(look, pages ? pages.first : 1, true);
  const last = pages ? runningPages(look, pages.last, pages.last === pages.first) : first;
  running(header, runningOf(look, 'header', first), pages ? { ...ctx, ...pageNumbers(pageMap, pages.first) } : ctx);
  running(footer, runningOf(look, 'footer', last), pages ? { ...ctx, ...pageNumbers(pageMap, pages.last) } : ctx);

  const t = store.state && store.state.type_look;
  fill(
    top,
    look.show_document_title ? h('div', { class: 'sheet-doc-title' }, ctx.title) : null,
    (look.generated || []).map((g2) => {
      const [key, fallback] = GENERATED[g2] || [null, g2];
      return h(
        'div',
        { class: 'sheet-generated', title: 'Made from the document when the PDF is laid out' },
        h('div', { class: 'sheet-generated-title' }, (t && key && t[key]) || fallback),
        h('div', { class: 'sheet-generated-note' }, 'Filled in when the PDF is laid out'),
      );
    }),
  );
  top.classList.toggle('hidden', !look.show_document_title && !(look.generated || []).length);

  fill(back, behind(look));
  const w = look.watermark;
  if (w && w.text) {
    mark.classList.remove('hidden');
    mark.textContent = w.text;
    mark.style.top = g.watermarkTop;
    if (/^#[0-9A-Fa-f]{6}$/.test(w.color)) mark.style.color = w.color;
    mark.style.opacity = percent(w.opacity_percent);
    mark.style.fontSize = `${w.size_pt || 64}pt`;
    mark.style.rotate = w.straight ? '35deg' : '';
  } else {
    mark.classList.add('hidden');
  }
}

/** ProseMirror node view for a section: a page sheet. */
export function sectionView(node) {
  const drawn = (cls) => h('div', { class: cls, contenteditable: 'false', 'aria-hidden': 'true' });
  const tag = drawn('sheet-tag');
  const header = drawn('sheet-header');
  const footer = drawn('sheet-footer');
  const top = drawn('sheet-top');
  const mark = drawn('sheet-watermark hidden');
  const back = drawn('sheet-back');
  const body = h('div', { class: 'sheet-body' });
  const dom = h('section', { class: 'doc-section sheet' }, back, tag, mark, header, top, body, footer);
  const s = { node, dom, header, footer, tag, top, mark, back };
  sheets.add(s);
  paint(s);
  return {
    dom,
    contentDOM: body,
    update(next) {
      if (next.type !== node.type) return false;
      s.node = next;
      paint(s);
      return true;
    },
    ignoreMutation(m) {
      if (m.type === 'selection') return false;
      return !body.contains(m.target);
    },
    destroy() {
      sheets.delete(s);
    },
  };
}

/** Repaints every sheet (new DocState: title, theme or Master Pages). */
export function repaintSheets() {
  for (const s of sheets) paint(s);
  applyTypeLook();
  schedulePageLayout();
}

/**
 * The page gap drawn before a block that starts a new page in the PDF: the
 * footer of the page before, the desk, and the header of the new page,
 * reaching the sheet's edges. Built for a ProseMirror widget.
 */
export function pageGap(section, brk) {
  const a = section.attrs;
  const look = lookFor(a.master_page);
  const ctx = { title: (store.state && store.state.title) || '', sectionTitle: a.title, numbering: look ? look.numbering : 'arabic' };
  const foot = h('div', { class: 'page-gap-foot' });
  const head = h('div', { class: 'page-gap-head' });
  const fillEl = h('div', { class: 'page-gap-fill' });
  const prev = pageNumbers(pageMap, brk.page - 1);
  const next = pageNumbers(pageMap, brk.page);
  const dom = h(
    'div',
    { class: 'page-gap', contenteditable: 'false', 'aria-hidden': 'true', 'data-page': String(brk.page) },
    fillEl,
    foot,
    h(
      'div',
      { class: 'page-gap-band' },
      brk.runsOn ? 'Page break in the PDF · the block above goes on over the break' : 'Page break in the PDF',
    ),
    head,
  );
  if (look) {
    const g = sheetGeometry(look);
    const m = look.margins;
    dom.style.marginLeft = `calc(-${m.left}mm - 1px)`;
    dom.style.marginRight = `calc(-${m.right}mm - 1px)`;
    dom.dataset.bodyMm = String(look.height_mm - m.top - m.bottom);
    foot.style.height = `${m.bottom}mm`;
    head.style.height = `${m.top}mm`;
    const f = h('div', { class: 'sheet-footer' });
    const hd = h('div', { class: 'sheet-header' });
    for (const [el, at] of [
      [f, g.footer],
      [hd, g.header],
    ]) {
      el.style.left = at.left;
      el.style.right = at.right;
      el.style.height = at.height;
    }
    const pages = sectionBreaks(pageMap, a.id, blockIds(section));
    const above = brk.page - 1;
    const kind = runningPages(look, above, !!pages && above === pages.first);
    running(f, runningOf(look, 'footer', kind), { ...ctx, ...prev });
    running(hd, runningOf(look, 'header', runningPages(look, brk.page, false)), { ...ctx, ...next });
    foot.append(f);
    head.append(hd);
  }
  return dom;
}

const PX_PER_MM = 96 / 25.4;
let layoutQueued = false;

/** Lays the page gaps out after the next paint. */
export function schedulePageLayout() {
  if (layoutQueued || typeof requestAnimationFrame !== 'function') return;
  layoutQueued = true;
  requestAnimationFrame(() => {
    layoutQueued = false;
    layoutPages();
  });
}

/**
 * Pads each page of a sheet to the height of the page's text area, so the
 * page gaps sit where the page ends (as near as the editor's line breaks
 * allow; a page the editor fills more than the PDF is not cut).
 */
export function layoutPages() {
  for (const s of sheets) {
    const { dom } = s;
    const look = lookFor(s.node.attrs.master_page);
    const gaps = dom.querySelectorAll(':scope > .sheet-body > .page-gap');
    if (!look || !gaps.length) continue;
    const m = look.margins;
    const bodyPx = (look.height_mm - m.top - m.bottom) * PX_PER_MM;
    let start = dom.getBoundingClientRect().top + m.top * PX_PER_MM;
    for (const gap of gaps) {
      const fillEl = gap.firstChild;
      const top = fillEl.getBoundingClientRect().top;
      fillEl.style.height = `${Math.max(0, Math.round(bodyPx - (top - start)))}px`;
      start = gap.getBoundingClientRect().bottom;
    }
    // The last page is a whole page too.
    const end = start + bodyPx + m.bottom * PX_PER_MM;
    const need = (end - dom.getBoundingClientRect().top) / PX_PER_MM;
    dom.style.minHeight = `${Math.max(look.height_mm, Math.ceil(need))}mm`;
  }
}

/** The PDF's type sizes and colours on the editor. */
export function applyTypeLook() {
  const el = document.getElementById('editor');
  if (!el) return;
  const t = store.state && store.state.type_look;
  for (const [k, v] of Object.entries(typeVars(t))) el.style.setProperty(k, v);
  el.classList.toggle('numbered-headings', !!(t && t.number_headings));
}
