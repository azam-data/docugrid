// Paste safety: whatever is pasted is reduced to plain structure before the
// editor sees it. Scripts, frames, forms, SVG, event handlers and unsafe
// links never reach the document, and nothing is fetched: parsing happens in
// an inert document that loads no resources and runs no scripts, and what
// comes out is built anew from the short list of elements and checked values
// below, never copied.
//
// Phase 11 keeps more of a copy from Word, Excel or a web page: the look of
// its text (`pastestyle.js`), Word's lists, tables (for a new Calc table)
// and pictures. `pasting.js` runs a paste; this file only reads the HTML.
import { Slice, Fragment } from 'prosemirror-model';
import { isSafeLink } from './schema.js';
import { markerAt } from './listlook.js';
import { applyElement, cssColor, readSheet } from './pastestyle.js';

// Dropped together with everything inside them (pictures are read first).
const DROP = new Set([
  'script', 'style', 'link', 'meta', 'base', 'title', 'head', 'template', 'noscript',
  'iframe', 'frame', 'frameset', 'object', 'embed', 'applet', 'param',
  'source', 'video', 'audio', 'track', 'canvas', 'map', 'area',
  'svg', 'math', 'form', 'input', 'button', 'select', 'option', 'textarea',
  'dialog', 'portal', 'xml', 'slot', 'hr', 'colgroup', 'col',
]);

const HEADINGS = new Set(['h1', 'h2', 'h3', 'h4', 'h5', 'h6']);

// Each makes a paragraph of its own, unless it holds other blocks.
const PARAGRAPHS = new Set([
  'p', 'pre', 'blockquote', 'div', 'section', 'article', 'header', 'footer', 'aside', 'main', 'nav',
  'figure', 'figcaption', 'dt', 'dd', 'caption', 'address', 'li', 'tr', 'td', 'th',
]);

const BLOCKS = [...HEADINGS, ...PARAGRAPHS, 'ul', 'ol', 'table'].join(',');

// The look an element has by its name.
const TAG_LOOK = {
  b: { bold: true }, strong: { bold: true }, i: { italic: true }, em: { italic: true },
  u: { underline: true }, ins: { underline: true }, s: { strike: true }, strike: { strike: true }, del: { strike: true },
  sup: { script: 'super' }, sub: { script: 'sub' },
};

// DocuGrid's own embeds and pills (copied inside the editor). They carry
// data attributes only; the editor validates them again when parsing.
const OWN = [
  ['div', 'data-kind', ['data-kind', 'data-json']],
  ['span', 'data-ref', ['class', 'data-ref']],
  ['span', 'data-cite', ['class', 'data-cite', 'data-cite-pages']],
  ['span', 'data-spark', ['class', 'data-spark', 'data-spark-style', 'data-spark-color']],
  ['span', 'data-latex', ['class', 'data-latex']],
  ['sup', 'data-note', ['class', 'data-note']],
  ['span', 'data-target', ['class', 'data-target']],
];

/** Most cells of one paste that become Calc tables (the app core's limit),
 * and most columns of one table. Bigger tables come in as text. */
export const MAX_TABLE_CELLS = 10000;
export const MAX_TABLE_COLUMNS = 200;
const MAX_PICTURES = 50;
const MAX_ALT = 200;

// Characters the document refuses in text.
const CONTROL = /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f-\u009f]/g;

const squeeze = (text) => text.replace(CONTROL, '').replace(/[\s\u00a0]+/g, ' ').trim();

/**
 * Reads pasted HTML. `keep`: with the fonts, sizes, colours and alignment
 * it had (`fonts`: the names the report can use); otherwise only structure,
 * bold, italic, underline, strikethrough, raised and lowered text and links stay, in the report's
 * style. `embeds`: tables and pictures are taken out as data, else a table
 * becomes text and pictures go.
 *
 * Returns `body` (clean elements), `tables` ({ slot, header, cells: rows of
 * { text, look } }), `pictures` ({ slot, base64 or null when only the
 * copy's RTF has it, alt, width in px or null }) and `left`, how many
 * pictures (`web`: on the web, never fetched; `other`) and big tables stay
 * out. A `slot` is an empty div in `body` where the embed goes (`fillSlot`).
 */
export function cleanHtml(html, { keep = false, embeds = false, fonts = null } = {}) {
  const parsed = new DOMParser().parseFromString(String(html), 'text/html');
  const doc = document.implementation.createHTMLDocument('');
  const body = doc.createElement('div');
  const sheet = readSheet(Array.from(parsed.querySelectorAll('style'), (s) => s.textContent).join('\n'));
  const paste = { doc, sheet, keep, embeds, fonts, tables: [], pictures: [], cells: 0, left: { web: 0, other: 0, tables: 0 } };
  wordLists(parsed.body);
  walk(parsed.body, body, applyElement({}, parsed.body, sheet), { paste });
  return { body, tables: paste.tables, pictures: paste.pictures, left: paste.left };
}

/** Clean elements as HTML for the editor's own (inert) parser. */
export function toHtml(body) {
  const serializer = new XMLSerializer();
  return Array.from(body.childNodes, (n) => serializer.serializeToString(n)).join('');
}

/** A clean HTML string in the report's style, without tables and pictures
 * (text dragged in from another program). */
export function sanitizeHtml(html) {
  return toHtml(cleanHtml(html).body);
}

/** Puts one of DocuGrid's embeds (`kind`, with the editor's attributes)
 * where a table or picture was, or takes the empty place out. */
export function fillSlot(slot, kind = null, attrs = null) {
  if (!kind) {
    slot.remove();
    return;
  }
  slot.setAttribute('data-kind', kind);
  slot.setAttribute('data-json', JSON.stringify(attrs));
}

// ---------------------------------------------------------------- the walk

/** Copies the content of `src` into `out`. `look` is the look it inherits.
 * `at`: `paste` (the job), `inline` (in a list item: blocks become lines),
 * `heading`, `link`, `index`, `quote`, `rtl`, `after` (where the pictures of a
 * paragraph wait until it ends) and `lists` (sublists found in an item). */
function walk(src, out, look, at) {
  for (const node of Array.from(src.childNodes)) {
    if (node.nodeType === 3) text(node.nodeValue, out, look, at);
    else if (node.nodeType === 1) element(node, out, look, at); // not comments
  }
}

function element(node, out, outer, at) {
  const { paste } = at;
  const { doc } = paste;
  const tag = node.localName;
  if (DROP.has(tag)) return;
  const own = ownElement(node, doc);
  if (own) {
    (own.localName === 'div' && at.after ? at.after : out).append(own);
    return;
  }
  const look = lookOf(node, outer, paste);
  if (look.hidden) return;
  if (tag === 'img') {
    picture(node, out, at);
  } else if (tag === 'br') {
    // Not a page break, nor a gap between paragraphs.
    const gap = !at.inline && !out.localName.match(/^(?:p|pre|h\d|a)$/) && (!out.lastChild || /^(?:p|pre|h\d|div|ul|ol)$/.test(out.lastChild.localName || ''));
    if (!gap && !/page-break|section-break/i.test(node.getAttribute('style') || '')) out.appendChild(doc.createElement('br'));
  } else if (tag === 'table') {
    table(node, out, look, at);
  } else if (tag === 'ul' || tag === 'ol') {
    if (at.lists) at.lists.push([node, look]);
    else if (at.inline) walk(node, out, look, at); // its items as lines
    else list(node, out, look, at);
  } else if (HEADINGS.has(tag)) {
    block(node, tag, out, look, { ...at, heading: !at.inline });
  } else if (PARAGRAPHS.has(tag)) {
    const quote = at.quote || tag === 'blockquote';
    if (!at.inline && node.querySelector(BLOCKS)) walk(node, out, look, { ...at, quote });
    else block(node, tag === 'pre' ? 'pre' : 'p', out, look, { ...at, quote });
  } else if (tag === 'a' || node.classList.contains('safe-link')) {
    const href = node.getAttribute(tag === 'a' ? 'href' : 'data-href');
    if (at.link || !isSafeLink(href) || href.startsWith('#')) {
      walk(node, out, look, at); // keep the text, drop the link
      return;
    }
    const a = doc.createElement('a');
    a.setAttribute('href', href);
    walk(node, a, look, { ...at, link: true });
    out.appendChild(a);
  } else if (node.classList.contains('index-mark') && !at.index) {
    // Words marked for the index, copied in the report; `schema.js` checks
    // the term.
    const mark = doc.createElement('span');
    mark.className = 'index-mark';
    for (const name of ['data-index', 'data-index-sub']) if (node.hasAttribute(name)) mark.setAttribute(name, node.getAttribute(name));
    walk(node, mark, look, { ...at, index: true });
    out.appendChild(mark);
  } else if (tag !== 'o:p' || squeeze(node.textContent)) {
    walk(node, out, look, at); // span, font, …: keep the text
  }
}

/** The spacing of a block copied in DocuGrid; schema.js checks it. */
function keepFormat(node, el) {
  if (node.hasAttribute('data-format')) el.setAttribute('data-format', node.getAttribute('data-format'));
}

/** A paragraph or heading; in a list item, a line of its own. Its pictures
 * come after it, and a paragraph that held only pictures goes. */
function block(node, tag, out, look, at) {
  const { doc, keep } = at.paste;
  if (at.inline) {
    if (out.hasChildNodes() && out.lastChild.localName !== 'br') out.appendChild(doc.createElement('br'));
    walk(node, out, look, at);
    return;
  }
  const el = doc.createElement(tag);
  const rtl = (node.closest('[dir]')?.getAttribute('dir') || '').toLowerCase() === 'rtl';
  if (rtl) el.setAttribute('dir', 'rtl');
  keepFormat(node, el);
  if (tag === 'p' || /^h[1-6]$/.test(tag)) {
    const mine = /\bdoc-(p|heading)\b/.test(node.className) ? node.className : '';
    const style = tag === 'p' && (/\bstyle-(callout|quote)\b/.exec(mine)?.[1] || (at.quote ? 'quote' : null));
    const align = /\balign-(center|end|justify)\b/.exec(mine)?.[1] || (keep ? paragraphAlign(look.align, rtl) : null);
    if (style) el.setAttribute('data-style', style);
    if (align) el.setAttribute('data-align', align);
  }
  const after = doc.createDocumentFragment();
  walk(node, el, look, { ...at, after });
  if (!after.hasChildNodes() || squeeze(el.textContent)) out.appendChild(el);
  out.appendChild(after);
}

function paragraphAlign(align, rtl) {
  if (align === 'center' || align === 'justify' || align === 'end') return align;
  return align === (rtl ? 'left' : 'right') ? 'end' : null;
}

function text(value, out, look, at) {
  const { doc, keep, fonts } = at.paste;
  let node = doc.createTextNode(value.replace(CONTROL, ''));
  const wrap = (tag, name, v) => {
    const el = doc.createElement(tag);
    if (name) el.setAttribute(name, String(v));
    el.appendChild(node);
    node = el;
  };
  if (squeeze(value) || value.includes('\u00a0') || look.underline || look.highlight) {
    if (keep) {
      // Black on white is the report's own look, and a link has its own.
      if (look.color && look.color !== '#000000' && !at.link) wrap('span', 'data-color', look.color);
      if (look.highlight && look.highlight !== '#ffffff') wrap('span', 'data-highlight', look.highlight);
      if (look.font && (!fonts || fonts.has(look.font))) wrap('span', 'data-font', look.font);
      if (look.size) wrap('span', 'data-size', look.size);
      if (look.spacing) wrap('span', 'data-spacing', look.spacing);
      if (look.smallCaps) wrap('span', 'class', 'small-caps');
    }
    if (look.script) wrap(look.script === 'sub' ? 'sub' : 'sup');
    if (look.strike) wrap('s');
    if (look.underline && !at.link) wrap('u');
    if (look.italic) wrap('em');
    if (look.bold && !at.heading) wrap('strong');
  }
  out.appendChild(node);
}

/** The look of an element's content: what it inherits, its name's, then
 * its styles. */
function lookOf(node, outer, { sheet }) {
  const tag = node.localName;
  const look = { ...outer, ...TAG_LOOK[tag] };
  const aligned = (node.getAttribute('align') || '').toLowerCase();
  if (['left', 'center', 'right', 'justify'].includes(aligned)) look.align = aligned;
  if (tag === 'font') {
    if (node.hasAttribute('color')) look.color = cssColor(node.getAttribute('color'));
    if (/^[A-Za-z0-9 ]{1,64}$/.test(node.getAttribute('face') || '')) look.font = node.getAttribute('face');
  }
  const highlight = outer.highlight;
  applyElement(look, node, sheet);
  // A paragraph's or page's shading is not a highlight on its text.
  if (PARAGRAPHS.has(tag) || HEADINGS.has(tag) || tag === 'table' || tag === 'body') look.highlight = highlight;
  return look;
}

function ownElement(node, doc) {
  for (const [tag, marker, attrs] of OWN) {
    if (node.localName !== tag || !node.hasAttribute(marker)) continue;
    const el = doc.createElement(tag);
    for (const a of attrs) {
      const v = node.getAttribute(a);
      if (v !== null) el.setAttribute(a, a === 'class' ? v.split(/\s+/).filter((c) => /^[a-z-]+$/.test(c)).join(' ') : v);
    }
    el.appendChild(doc.createTextNode(node.textContent || ''));
    return el;
  }
  return null;
}

// ---------------------------------------------------------------- lists

/** The first number of a list from elsewhere, and how each level counts, by
 * its first list; null for one that says nothing. schema.js checks it. */
function pastedLook(node) {
  const markers = [];
  let says = false;
  for (let l = node; l; l = l.querySelector('ol, ul')) {
    // A list of DocuGrid's own says it in `data-look`.
    if (l.classList.contains('sublist')) return null;
    const type = l.getAttribute('type');
    const kind = l.localName === 'ol' && /^[1aAiI]$/.test(type || '');
    says ||= kind || l.localName !== node.localName;
    markers.push(l.localName === 'ul' ? markerAt(null, false, markers.length) : `${kind ? type : '1'}.`);
  }
  const start = node.localName === 'ol' ? Number(node.getAttribute('start') ?? 1) : 1;
  return says || start !== 1 ? JSON.stringify({ ...(says && { markers }), start }) : null;
}

/** A list as the editor has it: each item its text, then one sublist. */
function list(node, out, look, at, nested = false) {
  const { doc } = at.paste;
  const el = doc.createElement(nested ? 'ul' : node.localName);
  if (nested) {
    el.className = 'sublist';
  } else {
    keepFormat(node, el);
    const look = node.getAttribute('data-look') || pastedLook(node);
    if (look) el.setAttribute('data-look', look);
  }
  const after = at.after || doc.createDocumentFragment();
  items(node, el, look, { ...at, after });
  if (el.hasChildNodes()) out.appendChild(el);
  if (!at.after) out.appendChild(after);
}

function items(node, el, look, at) {
  const { doc } = at.paste;
  for (const child of Array.from(node.children)) {
    if (DROP.has(child.localName)) continue;
    const own = lookOf(child, look, at.paste);
    if (own.hidden) continue;
    const inList = child.localName === 'ul' || child.localName === 'ol';
    if (inList && el.lastChild) {
      // A sublist written beside the items belongs to the one before it.
      sublist(el.lastChild, [[child, own]], at);
      continue;
    }
    const li = doc.createElement('li');
    const line = doc.createElement('div');
    line.className = 'li-text';
    const lists = inList ? [[child, own]] : [];
    if (!inList) walk(child, line, own, { ...at, inline: true, lists });
    li.appendChild(line);
    el.appendChild(li);
    sublist(li, lists, at);
  }
}

function sublist(li, lists, at) {
  for (const [node, look] of lists) {
    const there = li.lastChild.localName === 'ul' ? li.lastChild : null;
    if (there) items(node, there, look, { ...at, lists: null });
    else list(node, li, look, { ...at, inline: false, lists: null }, true);
  }
}

/** Word writes a list as paragraphs that name their level (`mso-list:l0
 * level2 lfo1`), each with its number or bullet as text: turns them into
 * lists. */
function wordLists(body) {
  const at = (p) => (p && p.localName === 'p' ? /mso-list:\s*l\d+\s+level(\d)/i.exec(p.getAttribute('style') || '') : null);
  for (const first of Array.from(body.querySelectorAll('p[style*="mso-list"]'))) {
    if (!first.parentNode || !at(first)) continue;
    // The list as [level, element] pairs, open from the outside in.
    let open = [];
    for (let p = first; at(p); ) {
      const next = p.nextElementSibling;
      const level = Number(at(p)[1]);
      const mark = Array.from(p.querySelectorAll('span[style*="mso-list"]')).find((s) => /mso-list:\s*ignore/i.test(s.getAttribute('style')));
      const tag = /^\(?[0-9A-Za-z\u09e6-\u09ef]{1,5}[.)]/.test(squeeze(mark?.textContent || '')) ? 'ol' : 'ul';
      if (mark) mark.remove();
      while (open.length && (open.at(-1)[0] > level || (open.at(-1)[0] === level && open.at(-1)[1].localName !== tag))) open.pop();
      if (!open.length || open.at(-1)[0] < level) {
        const el = body.ownerDocument.createElement(tag);
        if (open.length) open.at(-1)[1].lastElementChild.appendChild(el);
        else p.before(el);
        open = [...open, [level, el]];
      }
      const li = body.ownerDocument.createElement('li');
      for (const name of ['class', 'style', 'dir', 'align']) if (p.hasAttribute(name)) li.setAttribute(name, p.getAttribute(name));
      li.append(...p.childNodes);
      open.at(-1)[1].appendChild(li);
      p.remove();
      p = next;
    }
  }
}

// ---------------------------------------------------------------- tables

function table(node, out, look, at) {
  const { paste } = at;
  const { doc } = paste;
  const rows = Array.from(node.rows).filter((r) => !lookOf(r, look, paste).hidden);
  // A table that lays out a page (one cell, or tables in its cells) is not
  // data: its cells' content comes in as it stands.
  if (node.querySelector('table') || node.getAttribute('role') === 'presentation' || rows.reduce((n, r) => n + r.cells.length, 0) <= 1) {
    for (const row of rows) for (const cell of Array.from(row.cells)) walk(cell, out, cellLook(cell, look, paste), at);
    return;
  }
  const grid = paste.embeds && !at.inline ? tableGrid(rows, look, paste) : null;
  const cells = grid ? grid.length * grid[0].length : 0;
  if (grid && grid[0].length <= MAX_TABLE_COLUMNS && paste.cells + cells <= MAX_TABLE_CELLS) {
    paste.cells += cells;
    const slot = doc.createElement('div');
    out.appendChild(slot);
    paste.tables.push({ slot, header: holdsNames(rows[0], grid), cells: grid, merges: grid.merges });
    return;
  }
  if (paste.embeds && !at.inline) {
    if (!grid) return; // an empty table
    paste.left.tables += 1;
  }
  for (const row of rows) {
    const line = at.inline ? out : doc.createElement('p');
    if (at.inline && out.hasChildNodes()) out.appendChild(doc.createElement('br'));
    for (const cell of Array.from(row.cells)) {
      walk(cell, line, cellLook(cell, look, paste), { ...at, inline: true, after: null });
      line.appendChild(doc.createTextNode('\t'));
    }
    if (!at.inline) out.appendChild(line);
  }
}

const cellLook = (cell, look, paste) => lookOf(cell, lookOf(cell.parentNode, look, paste), paste);

/** The table's cells as shown, merged cells spread out (the text in the
 * first), without empty rows and columns at the end; null when empty. Its
 * `merges` are the merged cells, counted from 1. */
function tableGrid(rows, look, paste) {
  const grid = [];
  const taken = []; // per column, how many rows a cell above still covers
  const above = []; // and the look of that cell
  const merges = [];
  for (const row of rows) {
    const line = [];
    const skip = () => {
      while (taken[line.length] > 0) {
        taken[line.length] -= 1;
        line.push({ text: '', look: above[line.length] });
      }
    };
    for (const cell of Array.from(row.cells)) {
      skip();
      if (line.length > MAX_TABLE_COLUMNS) break;
      const across = Math.min(Math.max(1, cell.colSpan || 1), MAX_TABLE_COLUMNS + 1);
      const down = Math.max(1, cell.rowSpan || 1);
      const value = cellValue(cell, look, paste);
      if (across > 1 || down > 1) {
        const [top, left] = [grid.length + 1, line.length + 1];
        merges.push({ top, left, bottom: top + down - 1, right: left + across - 1 });
      }
      for (let i = 0; i < across; i += 1) {
        taken[line.length] = down - 1;
        above[line.length] = value.look;
        line.push(i === 0 ? value : { text: '', look: value.look });
      }
    }
    skip();
    grid.push(line);
    if (grid.length > MAX_TABLE_CELLS) break;
  }
  while (grid.length && grid.at(-1).every((c) => !c.text)) grid.pop();
  const width = Math.max(0, ...grid.map((r) => r.findLastIndex((c) => c.text) + 1));
  if (!width) return null;
  const cells = grid.map((r) => Array.from({ length: width }, (_, i) => r[i] || { text: '', look: {} }));
  cells.merges = merges
    .map((m) => ({ ...m, bottom: Math.min(m.bottom, cells.length), right: Math.min(m.right, width) }))
    .filter((m) => m.top <= m.bottom && m.left <= m.right && (m.top < m.bottom || m.left < m.right));
  return cells;
}

/** A cell's text on one line, and the look Calc can keep: bold and italic
 * when all of it is, one text colour, the fill, the alignment and the borders. */
function cellValue(cell, look, paste) {
  const runs = [];
  const collect = (el, outer) => {
    for (const node of Array.from(el.childNodes)) {
      if (node.nodeType === 3) runs.push([node.nodeValue, outer]);
      if (node.nodeType !== 1 || DROP.has(node.localName)) continue;
      const own = lookOf(node, outer, paste);
      if (own.hidden) continue;
      const line = node.localName === 'br' || PARAGRAPHS.has(node.localName);
      if (line) runs.push([' ', own]);
      collect(node, own);
    }
  };
  const base = cellLook(cell, look, paste);
  collect(cell, base);
  const value = { text: squeeze(runs.map((r) => r[0]).join('')), look: {} };
  if (!paste.keep) return value;
  const shown = runs.filter((r) => squeeze(r[0]));
  if (shown.length && shown.every((r) => r[1].bold)) value.look.bold = true;
  if (shown.length && shown.every((r) => r[1].italic)) value.look.italic = true;
  const textColor = shown[0]?.[1].color;
  if (textColor && textColor !== '#000000' && shown.every((r) => r[1].color === textColor)) value.look.color = textColor;
  const align = shown.length ? shown[0][1].align : base.align;
  if (['left', 'center', 'right'].includes(align)) value.look.align = align;
  const fill = {};
  for (const el of [cell.parentNode, cell]) applyElement(fill, el, paste.sheet);
  const color = fill.highlight || cssColor(cell.getAttribute('bgcolor') || '');
  if (color && color !== '#ffffff') value.look.fill = color;
  // Excel writes its default, the bottom, on every cell.
  if (['top', 'middle'].includes(fill.valign)) value.look.valign = fill.valign;
  const edges = Object.entries(applyElement({}, cell, paste.sheet).edges || {}).filter(([, edge]) => edge);
  if (edges.length) value.look.borders = Object.fromEntries(edges);
  return value;
}

/** Whether the first row holds column names: marked so, or no plain number
 * in it but years (2024, 2025 …). A table of one row holds only data. */
function holdsNames(row, grid) {
  if (grid.length < 2) return false;
  if (Array.from(row.cells).every((c) => c.localName === 'th')) return true;
  const number = (t) => /^[-(]?[\d,]*\.?\d+%?\)?$/.test(t) && !/^(?:19|20)\d\d$/.test(t);
  return grid[0].some((c) => c.text) && !grid[0].some((c) => number(c.text));
}

// ---------------------------------------------------------------- pictures

function picture(node, out, at) {
  const { doc, embeds, pictures, left } = at.paste;
  if (!embeds) return;
  const style = node.getAttribute('style') || '';
  const size = (name) => {
    const n = Number.parseFloat(node.getAttribute(name) || new RegExp(`(?:^|;)\\s*${name}:\\s*([\\d.]+)px`, 'i').exec(style)?.[1]);
    return Number.isNaN(n) ? null : n;
  };
  const [width, height] = [size('width'), size('height')];
  if ((width !== null && width <= 2) || (height !== null && height <= 2)) return; // a tracking pixel
  const src = node.getAttribute('src') || '';
  const data = /^data:image\/(?:png|jpe?g);base64,([A-Za-z0-9+/=\s]+)$/i.exec(src);
  if (/^(?:https?:)?\/\//i.test(src)) {
    left.web += 1;
    return;
  }
  if ((!data && !/^(?:file|cid):/i.test(src)) || pictures.length >= MAX_PICTURES) {
    left.other += 1;
    return;
  }
  const slot = doc.createElement('div');
  (at.after || out).append(slot);
  pictures.push({ slot, base64: data ? data[1].replace(/\s+/g, '') : null, alt: altText(node), width });
}

/** A picture's description, without the note Word adds to its own. */
function altText(node) {
  const alt = squeeze(node.getAttribute('alt') || '');
  return alt.replace(/\s*(?:Description automatically generated|AI-generated content may be incorrect\.?)$/i, '').slice(0, MAX_ALT);
}

/** Second pass on the parsed slice: drop anything unsafe that slipped by. */
export function sanitizeSlice(slice, schema) {
  const fix = (fragment) => {
    const nodes = [];
    fragment.forEach((node) => {
      let n = node;
      if (n.isText) {
        const marks = n.marks.filter((m) => m.type !== schema.marks.link || isSafeLink(m.attrs.href));
        n = n.mark(marks);
      } else if (n.content.size) {
        n = n.copy(fix(n.content));
      }
      // Pasted blocks get fresh ids.
      if (n.type.spec.attrs && 'id' in n.type.spec.attrs && n.type.name !== 'section') {
        n = n.type.create({ ...n.attrs, id: null }, n.content, n.marks);
      }
      nodes.push(n);
    });
    return Fragment.from(nodes);
  };
  return new Slice(fix(slice.content), slice.openStart, slice.openEnd);
}
