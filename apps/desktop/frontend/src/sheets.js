// Page view (part 1): each section of the document is drawn as a page sheet
// at its Master Page's paper size and margins, with the running header and
// footer, the watermark and what the PDF prints at the top of the section
// (document title, lists). Typing stays in the sheet's body, which is the
// section's content; everything else on the sheet is drawn, not edited.
// Page breaks inside a long section come in part 2, so a long section is
// one tall sheet for now.
import { h, fill } from './dom.js';
import { store } from './store.js';
import { runningPieces, runningEmpty, sheetGeometry, sheetTag, typeVars } from './pagelook.js';

const sheets = new Set(); // live section views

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
    runningPieces(parts, ctx).map((p) =>
      p.kind === 'field' ? h('span', { class: 'sheet-field', title: p.tip }, p.text) : h('span', null, `${p.text} `),
    ),
  );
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
  const { node, dom, header, footer, tag, top, mark } = s;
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
  running(header, look.header, ctx);
  running(footer, look.footer, ctx);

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

  const w = look.watermark;
  if (w && w.text) {
    mark.classList.remove('hidden');
    mark.textContent = w.text;
    mark.style.top = g.watermarkTop;
    if (/^#[0-9A-Fa-f]{6}$/.test(w.color)) mark.style.color = w.color;
    mark.style.opacity = String(Math.min(100, Math.max(0, w.opacity_percent)) / 100);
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
  const body = h('div', { class: 'sheet-body' });
  const dom = h('section', { class: 'doc-section sheet' }, tag, mark, header, top, body, footer);
  const s = { node, dom, header, footer, tag, top, mark };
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
}

/** The PDF's type sizes and colours on the editor. */
export function applyTypeLook() {
  const el = document.getElementById('editor');
  if (!el) return;
  const t = store.state && store.state.type_look;
  for (const [k, v] of Object.entries(typeVars(t))) el.style.setProperty(k, v);
  el.classList.toggle('numbered-headings', !!(t && t.number_headings));
}
