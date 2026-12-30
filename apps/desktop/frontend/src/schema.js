// The editor schema mirrors the document AST (crates/docugrid-ast) one to one,
// so every edit can be expressed as AST commands for Rust to check and apply.
import { isSpacing } from './charactermodel.js';
import { isTerm, termLabel } from './indexmodel.js';
import { readLook } from './listlook.js';
import { ownFormatCss } from './ownstylesmodel.js';
import { cleanFormat, isStyleId, readFormat } from './paragraphmodel.js';
import { readSidebar } from './sidebarmodel.js';
import { Schema } from 'prosemirror-model';

export const COLOR_RE = /^#[0-9a-fA-F]{6}$/;
const ID_RE = /^[A-Za-z0-9_-]{1,64}$/;
const ASSET_RE = /^[0-9a-f]{64}\.(svg|png|jpg)$/;

/** Same rule as the AST: https:// (no user info, ASCII host), mailto:, #block-id. */
export function isSafeLink(href) {
  if (typeof href !== 'string' || href.length === 0 || href.length > 2048) return false;
  if (/[\s\\"<>\u0000-\u001f\u007f]/.test(href)) return false;
  if (href.startsWith('#')) return ID_RE.test(href.slice(1));
  if (href.startsWith('mailto:')) {
    const addr = href.slice(7);
    return addr.includes('@') && !addr.startsWith('@');
  }
  if (href.startsWith('https://')) {
    const authority = href.slice(8).split(/[/?#]/)[0];
    return authority.length > 0 && /^[A-Za-z0-9.\-:[\]]+$/.test(authority);
  }
  return false;
}

// span: null = the default for the block's kind, true/false = set by the
// writer. Only used when the section has page columns.
// track: null or who put its end (or a block without a text: all of it) in,
// took it out, or changed how it looks (Phase TC), as the AST has it.
const blockAttrs = { id: { default: null }, dir: { default: 'auto' }, lang: { default: null }, span: { default: null }, track: { default: null } };

// Running text also has its spacing and indents (`paragraphmodel.js`); null:
// all automatic. sidebar: null, or the box beside the text it is in
// (`sidebarmodel.js`).
const textAttrs = { ...blockAttrs, format: { default: null }, sidebar: { default: null } };

/** What a paragraph, heading or list keeps when it becomes another of them. */
export const keptAttrs = ({ attrs: { id, dir, lang, span, format, sidebar, track } }) => ({ id, dir, lang, span, format, sidebar, track });

/** `format` without what only a paragraph can have. */
export const forOthers = (format) => cleanFormat({ ...format, tabs: undefined, drop_cap_lines: undefined });

/** The list that paragraph `node` becomes, with `content` in its one item,
 * marked as `look` says (`listlook.js`). */
export function listOf(node, ordered, content = node.content, look = null) {
  const { nodes } = schema;
  const { track, format, ...kept } = keptAttrs(node);
  const ends = track && { ...track };
  if (ends) delete ends.formatted;
  const text = nodes.item_text.create({ track: ends && Object.keys(ends).length ? ends : null }, content);
  return nodes.list.create({ ...kept, format: forOthers(format), ordered, look }, [nodes.list_item.create(null, [text])]);
}

/** The room at the start of a callout or a quote, as in app.css, in px. */
const STYLE_INSET = 12;

/** What the classic editor shows of a block's tracked changes: which, and
 * whose. */
export function trackAttrs(node) {
  const { inserted, deleted, formatted } = node.attrs.track || {};
  const sign = (deleted && 'out') || (inserted && 'in') || (formatted && 'look') || null;
  return { 'data-track': sign, 'data-by': (deleted || inserted || formatted)?.author ?? null };
}

function domAttrs(node, extra) {
  const a = { 'data-id': node.attrs.id || '', ...trackAttrs(node) };
  if (node.attrs.dir !== 'auto') a.dir = node.attrs.dir;
  if (node.attrs.lang) a.lang = node.attrs.lang;
  if (node.attrs.span !== null) a['data-span'] = String(node.attrs.span);
  if (node.attrs.sidebar) {
    a['data-sidebar'] = JSON.stringify(node.attrs.sidebar);
    a['data-sidebar-text'] = node.attrs.sidebar.text ?? 'normal';
  }
  if (node.attrs.format) {
    if (node.attrs.format.drop_cap_lines) a['data-drop-cap'] = '';
    a['data-format'] = JSON.stringify(node.attrs.format);
    if (node.attrs.format.style) a['data-own-style'] = node.attrs.format.style;
    // ProseMirror sets it as a property, which the CSP allows.
    a.style = ownFormatCss(node.attrs.format, ['callout', 'quote'].includes(node.attrs.style) ? STYLE_INSET : 0);
  }
  return { ...a, ...extra };
}

function atom(name, extraAttrs, cls, check = () => true) {
  return {
    group: 'block',
    atom: true,
    selectable: true,
    draggable: true,
    attrs: { ...blockAttrs, ...extraAttrs },
    toDOM: (node) => {
      const data = {};
      for (const key of Object.keys(extraAttrs)) data[key] = node.attrs[key];
      return ['div', domAttrs(node, { class: `doc-block embed ${cls}`, 'data-kind': name, 'data-json': JSON.stringify(data) })];
    },
    // Copy and paste inside the editor keeps embeds; values are checked
    // again by Rust, and nothing here can load a resource.
    parseDOM: [
      {
        tag: `div[data-kind="${name}"]`,
        getAttrs: (dom) => {
          try {
            const data = JSON.parse(dom.getAttribute('data-json') || 'null');
            if (!data || typeof data !== 'object' || Array.isArray(data)) return false;
            const attrs = {};
            for (const key of Object.keys(extraAttrs)) {
              if (key in data) attrs[key] = data[key];
            }
            return check(attrs) ? attrs : false;
          } catch {
            return false;
          }
        },
      },
    ],
  };
}

/** `{ attr: value }` when a pasted element's attribute holds one of
 * `values`, else nothing. */
function oneOf(dom, name, attr, values) {
  const v = dom.getAttribute(name);
  return values.includes(v) ? { [attr]: v } : {};
}

const pastedAlign = (dom) => oneOf(dom, 'data-align', 'align', ['center', 'end', 'justify']);

const pastedSidebar = (dom) => readSidebar(dom.getAttribute('data-sidebar'));

const pastedFormat = (dom) => readFormat(dom.getAttribute('data-format'));

const pastedList = (dom, ordered) => ({ ordered, look: readLook(dom.getAttribute('data-look'), ordered), format: pastedFormat(dom), sidebar: pastedSidebar(dom) });

/** A copied note's attributes; Rust checks its inlines again. */
function pastedNote(dom) {
  try {
    const { inlines, endnote } = JSON.parse(dom.getAttribute('data-note'));
    return Array.isArray(inlines) && inlines.length ? { inlines, endnote: endnote === true } : false;
  } catch {
    return false;
  }
}

/** The direction and spacing that a pasted block came with. */
const pastedLook = (dom) => ({ ...oneOf(dom, 'dir', 'dir', ['rtl']), format: pastedFormat(dom), sidebar: pastedSidebar(dom) });

/** How a mark with a value is read from a paste: the cleaner's own span
 * (`data-color` …), its value checked again. */
function pastedValue(name, check, read = (v) => v) {
  return [
    {
      tag: `span[data-${name}]`,
      getAttrs: (dom) => {
        const value = dom.getAttribute(`data-${name}`);
        return check(value) ? { value: read(value) } : false;
      },
    },
  ];
}

const isFontName = (v) => /^[A-Za-z0-9 ]{1,64}$/.test(v);
const isHalfPoints = (v) => Number.isInteger(Number(v)) && Number(v) >= 2 && Number(v) <= 1638;

function styledSpan(apply) {
  return (mark) => {
    const el = document.createElement('span');
    apply(el, mark.attrs.value);
    return { dom: el, contentDOM: el };
  };
}

/** A tracked change (Phase TC): who made it and when. Never pasted. */
function tracked(cls, what) {
  return {
    attrs: { author: {}, at: {} },
    inclusive: false,
    toDOM: ({ attrs }) => ['span', { class: cls, title: `${what} by ${attrs.author}`, 'data-by': attrs.author }, 0],
  };
}

export const schema = new Schema({
  nodes: {
    doc: { content: 'section+' },
    section: {
      content: 'block+',
      // columns: null or { count: 2..4, gap_mm: 4..20 }. canvas: null, or a
      // free-layout section's pages and frames as in Rust (Phase 14).
      attrs: { id: { default: null }, master_page: { default: 'report-body' }, title: { default: null }, columns: { default: null }, canvas: { default: null } },
      isolating: true,
      defining: true,
      toDOM: (node) => {
        const a = { class: 'doc-section', 'data-section': node.attrs.id || '', 'data-master': node.attrs.master_page };
        if (node.attrs.columns) {
          // The CSP allows no inline styles, so the look comes from app.css.
          a['data-columns'] = String(node.attrs.columns.count);
          a['data-col-gap'] = String(node.attrs.columns.gap_mm);
          if (node.attrs.columns.line) a['data-col-line'] = '1';
        }
        return ['section', a, 0];
      },
      parseDOM: [{ tag: 'section.doc-section', getAttrs: () => ({}) }],
    },
    paragraph: {
      group: 'block',
      content: 'inline*',
      attrs: { ...textAttrs, style: { default: 'normal' }, align: { default: 'start' } },
      toDOM: (node) => [
        'p',
        domAttrs(node, { class: `doc-block doc-p style-${node.attrs.style} align-${node.attrs.align}` }),
        0,
      ],
      parseDOM: [
        // The attributes are those that `toDOM` writes; the core reads what is pasted.
        { tag: 'p', getAttrs: (dom) => ({ ...pastedLook(dom), ...pastedAlign(dom), ...oneOf(dom, 'data-style', 'style', ['callout', 'quote']) }) },
        { tag: 'blockquote', getAttrs: () => ({ style: 'quote' }) },
        { tag: 'pre' },
        { tag: 'div', priority: 10 },
      ],
    },
    heading: {
      group: 'block',
      content: 'inline*',
      defining: true,
      attrs: { ...textAttrs, level: { default: 1 }, align: { default: 'start' } },
      toDOM: (node) => [
        `h${node.attrs.level}`,
        domAttrs(node, { class: `doc-block doc-heading h${node.attrs.level} align-${node.attrs.align}` }),
        0,
      ],
      parseDOM: [1, 2, 3, 4, 5, 6].map((n) => ({ tag: `h${n}`, getAttrs: (dom) => ({ ...pastedLook(dom), ...pastedAlign(dom), level: n }) })),
    },
    list: {
      group: 'block',
      content: 'list_item+',
      attrs: { ...textAttrs, ordered: { default: false }, look: { default: null } },
      toDOM: (node) => [node.attrs.ordered ? 'ol' : 'ul', domAttrs(node, { class: 'doc-block doc-list', ...(node.attrs.look && { 'data-look': JSON.stringify(node.attrs.look) }) }), 0],
      parseDOM: [
        { tag: 'ul', getAttrs: (dom) => pastedList(dom, false) },
        { tag: 'ol', getAttrs: (dom) => pastedList(dom, true) },
      ],
    },
    list_item: {
      content: 'item_text sublist?',
      defining: true,
      toDOM: () => ['li', 0],
      parseDOM: [{ tag: 'li' }],
    },
    item_text: {
      content: 'inline*',
      attrs: { track: blockAttrs.track },
      toDOM: (node) => ['div', { class: 'li-text', ...trackAttrs(node) }, 0],
      parseDOM: [{ tag: 'div.li-text' }],
    },
    sublist: {
      content: 'list_item+',
      toDOM: () => ['ul', { class: 'sublist' }, 0],
      parseDOM: [{ tag: 'ul.sublist', priority: 60 }],
    },
    table_ref: atom('table', { table: { default: '' }, layout: { default: 'fit_margin' }, lines: { default: 'all' }, caption: { default: [] } }, 'embed-table-ref'),
    chart_ref: atom('chart', { chart: { default: '' }, width: { default: 'full_margin' }, place: { default: 'center' }, wrap: { default: false }, caption: { default: [] } }, 'embed-chart-ref'),
    equation: atom('equation', { latex: { default: '' } }, 'math-block'),
    image: atom(
      'image',
      { asset: { default: '' }, alt: { default: '' }, crop: { default: null }, rotate: { default: 0 }, border: { default: null }, width: { default: null }, place: { default: 'center' }, wrap: { default: false }, caption: { default: [] } },
      'embed-image',
      (a) => typeof a.asset === 'string' && ASSET_RE.test(a.asset),
    ),
    page_break: atom('page_break', {}, 'page-break'),
    column_break: atom('column_break', {}, 'column-break'),
    index: atom('index', {}, 'index-list'),
    contents: atom(
      'contents',
      { list: { default: 'headings' }, title: { default: null }, levels: { default: null } },
      'contents-list',
      (a) => ['headings', 'tables', 'figures'].includes(a.list) && [null, undefined, 1, 2, 3].includes(a.levels) && (a.title === null || a.title === undefined || typeof a.title === 'string'),
    ),
    bibliography: atom('bibliography', { all: { default: false } }, 'bibliography', (a) => a.all === undefined || typeof a.all === 'boolean'),
    text: { group: 'inline' },
    data_pill: {
      group: 'inline',
      inline: true,
      atom: true,
      attrs: { reference: { default: '' } },
      toDOM: (node) => ['span', { class: 'data-pill', 'data-ref': node.attrs.reference }, node.attrs.reference],
      parseDOM: [{ tag: 'span.data-pill[data-ref]', getAttrs: (dom) => ({ reference: dom.getAttribute('data-ref') }) }],
    },
    citation: {
      group: 'inline',
      inline: true,
      atom: true,
      attrs: { source: { default: '' }, pages: { default: null } },
      toDOM: ({ attrs }) => ['span', { class: 'citation', 'data-cite': attrs.source, 'data-cite-pages': attrs.pages }],
      parseDOM: [
        {
          tag: 'span.citation[data-cite]',
          getAttrs: (dom) => {
            const source = dom.getAttribute('data-cite');
            const pages = dom.getAttribute('data-cite-pages');
            return /^[A-Za-z0-9_-]{1,64}$/.test(source) ? { source, pages: pages && pages.length <= 40 ? pages : null } : false;
          },
        },
      ],
    },
    sparkline: {
      group: 'inline',
      inline: true,
      atom: true,
      attrs: { reference: { default: '' }, style: { default: 'line' }, color: { default: null } },
      toDOM: ({ attrs }) => ['span', { class: 'inline-sparkline', 'data-spark': attrs.reference, 'data-spark-style': attrs.style, 'data-spark-color': attrs.color }],
      parseDOM: [
        {
          tag: 'span.inline-sparkline[data-spark]',
          getAttrs: (dom) => {
            const color = dom.getAttribute('data-spark-color');
            return {
              reference: dom.getAttribute('data-spark'),
              style: dom.getAttribute('data-spark-style') === 'bars' ? 'bars' : 'line',
              color: COLOR_RE.test(color || '') ? color : null,
            };
          },
        },
      ],
    },
    math_inline: {
      group: 'inline',
      inline: true,
      atom: true,
      attrs: { latex: { default: '' } },
      toDOM: (node) => ['span', { class: 'math-inline', 'data-latex': node.attrs.latex }, node.attrs.latex],
      parseDOM: [{ tag: 'span.math-inline[data-latex]', getAttrs: (dom) => ({ latex: dom.getAttribute('data-latex') }) }],
    },
    cross_ref: {
      group: 'inline',
      inline: true,
      atom: true,
      attrs: { target: { default: '' } },
      toDOM: (node) => ['span', { class: 'cross-ref', 'data-target': node.attrs.target }, 'see ↗'],
      parseDOM: [
        {
          tag: 'span.cross-ref[data-target]',
          getAttrs: (dom) => {
            const t = dom.getAttribute('data-target');
            return ID_RE.test(t) ? { target: t } : false;
          },
        },
      ],
    },
    footnote: {
      group: 'inline',
      inline: true,
      atom: true,
      attrs: { inlines: { default: [] }, endnote: { default: false } },
      toDOM: ({ attrs }) => ['sup', { class: 'footnote-mark', 'data-note': JSON.stringify(attrs) }, attrs.endnote ? '‡' : '†'],
      parseDOM: [{ tag: 'sup[data-note]', priority: 60, getAttrs: pastedNote }],
    },
    line_break: {
      group: 'inline',
      inline: true,
      selectable: false,
      toDOM: () => ['br'],
      parseDOM: [{ tag: 'br' }],
    },
  },
  marks: {
    // A style of the report's own for words (Phase 12), round what is set on
    // the words themselves.
    own_style: {
      attrs: { id: {} },
      toDOM: ({ attrs }) => ['span', { 'data-own-style': attrs.id }, 0],
      parseDOM: [{ tag: 'span[data-own-style]', getAttrs: (dom) => isStyleId(dom.dataset.ownStyle) && { id: dom.dataset.ownStyle } }],
    },
    bold: {
      toDOM: () => ['strong', 0],
      parseDOM: [{ tag: 'strong' }, { tag: 'b' }],
    },
    italic: {
      toDOM: () => ['em', 0],
      parseDOM: [{ tag: 'em' }, { tag: 'i' }],
    },
    underline: {
      toDOM: () => ['u', 0],
      parseDOM: [{ tag: 'u' }, { tag: 'ins' }],
    },
    strike: {
      toDOM: () => ['s', 0],
      parseDOM: [{ tag: 's' }, { tag: 'strike' }, { tag: 'del' }],
    },
    // Set through the CSS object model (allowed by the CSP), never as
    // style attributes in markup; values are checked first.
    color: {
      attrs: { value: {} },
      toDOM: styledSpan((el, v) => {
        if (COLOR_RE.test(v)) el.style.color = v;
      }),
      parseDOM: pastedValue('color', (v) => COLOR_RE.test(v)),
    },
    highlight: {
      attrs: { value: {} },
      toDOM: styledSpan((el, v) => {
        if (COLOR_RE.test(v)) el.style.backgroundColor = v;
      }),
      parseDOM: pastedValue('highlight', (v) => COLOR_RE.test(v)),
    },
    font: {
      attrs: { value: {} },
      toDOM: styledSpan((el, v) => {
        if (isFontName(v)) el.style.fontFamily = `"${v}"`;
      }),
      parseDOM: pastedValue('font', isFontName),
    },
    size: {
      attrs: { value: {} },
      toDOM: styledSpan((el, v) => {
        if (isHalfPoints(v)) el.style.fontSize = `${Number(v) / 2}pt`;
      }),
      parseDOM: pastedValue('size', isHalfPoints, Number),
    },
    // Phase WP: raised or lowered text ('super' or 'sub').
    script: {
      attrs: { value: {} },
      toDOM: (mark) => [mark.attrs.value === 'sub' ? 'sub' : 'sup', 0],
      parseDOM: [
        { tag: 'sup:not(.footnote-mark)', attrs: { value: 'super' } },
        { tag: 'sub', attrs: { value: 'sub' } },
      ],
    },
    small_caps: {
      toDOM: () => ['span', { class: 'small-caps' }, 0],
      parseDOM: [{ tag: 'span.small-caps' }],
    },
    // In tenths of a point.
    letter_spacing: {
      attrs: { value: {} },
      toDOM: styledSpan((el, v) => {
        if (isSpacing(v)) el.style.letterSpacing = `${Number(v) / 10}pt`;
      }),
      parseDOM: pastedValue('spacing', isSpacing, Number),
    },
    link: {
      attrs: { href: {} },
      inclusive: false,
      // Rendered as a span, never <a>: a click can't navigate anywhere.
      toDOM: (m) => ['span', { class: 'safe-link', 'data-href': m.attrs.href, title: m.attrs.href }, 0],
      parseDOM: [
        {
          tag: 'a[href]',
          getAttrs: (dom) => {
            const href = dom.getAttribute('href');
            return isSafeLink(href) ? { href } : false;
          },
        },
        {
          tag: 'span.safe-link[data-href]',
          getAttrs: (dom) => {
            const href = dom.getAttribute('data-href');
            return isSafeLink(href) ? { href } : false;
          },
        },
      ],
    },
    // Words with a comment (Phase TC); they can have more than one. Nothing
    // reads it from a paste: a copy of the words has no comment.
    comment: {
      attrs: { id: {} },
      inclusive: false,
      excludes: '',
      toDOM: ({ attrs }) => ['span', { class: 'comment-mark', 'data-comment': attrs.id }, 0],
    },
    inserted: tracked('change-in', 'Added'),
    deleted: tracked('change-out', 'Taken out'),
    // How words looked before that was changed (Phase TC), as AST marks.
    formatted: {
      attrs: { author: {}, at: {}, was: {} },
      inclusive: false,
      toDOM: ({ attrs }) => ['span', { class: 'change-look', title: `Formatted by ${attrs.author}`, 'data-by': attrs.author }, 0],
    },
    // Lists the words in the report's index (Phase 11).
    index_term: {
      attrs: { term: {}, sub: { default: null } },
      inclusive: false,
      toDOM: ({ attrs }) => ['span', { class: 'index-mark', 'data-index': attrs.term, 'data-index-sub': attrs.sub, title: `In the index: ${termLabel(attrs)}` }, 0],
      parseDOM: [
        {
          tag: 'span.index-mark[data-index]',
          getAttrs: (dom) => {
            const attrs = { term: dom.getAttribute('data-index'), sub: dom.getAttribute('data-index-sub') };
            return isTerm(attrs.term) && (attrs.sub === null || isTerm(attrs.sub)) ? attrs : false;
          },
        },
      ],
    },
  },
});

export { ASSET_RE, ID_RE };
