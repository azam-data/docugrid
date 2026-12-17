// Page view: how a section's sheet looks in the editor, worked out from the
// Master Page that Rust sends in DocState.page_looks, and (part 2) where the
// PDF breaks the pages, from the page map. Pure functions, so they can be
// tested without a page.

import { cssFontList } from './fontlist.js';

/** What the PDF prints for a page number in each style (a sample: the real
 * number is known only when the PDF is laid out). Typst prints "1" when the
 * Master Page has no numbering but a header or footer asks for the number. */
const NUMBER_SAMPLE = {
  none: '1',
  arabic: '1',
  lower_roman: 'i',
  upper_roman: 'I',
  bangla: '১',
  arabic_indic: '١',
};

export function numberSample(numbering) {
  return NUMBER_SAMPLE[numbering] || '1';
}

function roman(n) {
  const table = [
    [1000, 'M'], [900, 'CM'], [500, 'D'], [400, 'CD'], [100, 'C'], [90, 'XC'],
    [50, 'L'], [40, 'XL'], [10, 'X'], [9, 'IX'], [5, 'V'], [4, 'IV'], [1, 'I'],
  ];
  let out = '';
  for (const [v, s] of table) {
    while (n >= v) {
      out += s;
      n -= v;
    }
  }
  return out;
}

const digits = (n, zero) => String(n).replace(/[0-9]/g, (d) => String.fromCharCode(zero + Number(d)));

/** A page number as the PDF prints it in each numbering style. */
export function formatPageNumber(n, numbering) {
  if (!Number.isInteger(n) || n < 0) return numberSample(numbering);
  switch (numbering) {
    case 'lower_roman':
      return n > 0 && n < 4000 ? roman(n).toLowerCase() : String(n);
    case 'upper_roman':
      return n > 0 && n < 4000 ? roman(n) : String(n);
    case 'bangla':
      return digits(n, 0x09e6);
    case 'arabic_indic':
      return digits(n, 0x0660);
    default:
      return String(n);
  }
}

/**
 * The pieces of one header or footer slot, in order. Text parts come out as
 * text; the page number and page count come out as marked fields: the real
 * numbers when the page map has them (ctx.page, ctx.count), else samples.
 * @param {Array<{type: string, text?: string}>} parts
 * @param {{ title: string, sectionTitle: string|null, numbering: string, page?: number, count?: number }} ctx
 */
export function runningPieces(parts, ctx) {
  const out = [];
  for (const p of parts || []) {
    switch (p.type) {
      case 'text':
        out.push({ kind: 'text', text: p.text || '' });
        break;
      case 'document_title':
        out.push({ kind: 'text', text: ctx.title || '' });
        break;
      case 'section_title':
        out.push({ kind: 'text', text: ctx.sectionTitle || '' });
        break;
      case 'page_number':
        out.push(
          ctx.page != null
            ? { kind: 'field', text: formatPageNumber(ctx.page, ctx.numbering), tip: 'Page number, as the PDF prints it' }
            : { kind: 'field', text: numberSample(ctx.numbering), tip: 'Page number: the PDF fills it in when it lays out the pages' },
        );
        break;
      case 'page_count':
        out.push(
          ctx.count != null
            ? { kind: 'field', text: String(ctx.count), tip: 'Number of pages, as the PDF prints it' }
            : { kind: 'field', text: 'N', tip: 'Number of pages: the PDF fills it in when it lays out the pages' },
        );
        break;
      default:
        break;
    }
  }
  return out;
}

/** True when a header or footer has nothing in any slot. */
export function runningEmpty(r) {
  return !r || ['start', 'center', 'end'].every((k) => !(r[k] && r[k].length));
}

const mm = (v) => `${Math.round(v * 100) / 100}mm`;

/**
 * Sizes of a sheet, as CSS lengths. The header sits in the top margin with
 * its foot 30% of the margin above the text area, and the footer in the
 * bottom margin 30% of it below the text area, as Typst places them.
 */
export function sheetGeometry(look) {
  const m = look.margins;
  return {
    width: mm(look.width_mm),
    minHeight: mm(look.height_mm),
    padding: `${mm(m.top)} ${mm(m.right)} ${mm(m.bottom)} ${mm(m.left)}`,
    header: { left: mm(m.left), right: mm(m.right), height: mm(m.top * 0.7) },
    footer: { left: mm(m.left), right: mm(m.right), height: mm(m.bottom * 0.7) },
    watermarkTop: mm(look.height_mm / 2),
  };
}

/** Cap height of Noto Sans, in em: Typst measures a line from the cap
 * height to the baseline, then adds the leading. */
const CAP_HEIGHT_EM = 0.714;

/** CSS custom properties for the editor's type, from DocState.type_look. */
export function typeVars(t) {
  if (!t) return {};
  const pt = (v) => `${Math.round(v * 100) / 100}pt`;
  return {
    '--dg-body-size': pt(t.body_size_pt),
    '--dg-h1-size': pt(t.heading_size_pt[0]),
    '--dg-h2-size': pt(t.heading_size_pt[1]),
    '--dg-h3-size': pt(t.heading_size_pt[2]),
    '--dg-line-height': String(Math.round((CAP_HEIGHT_EM + t.leading_em) * 1000) / 1000),
    '--dg-text-color': t.text_color,
    '--dg-heading-color': t.heading_color,
    '--dg-link-color': t.link_color,
    '--dg-callout-fill': t.callout_fill,
    '--dg-font': cssFontList(t.font),
  };
}

/** Label shown above a sheet: Master Page name, and columns if any. */
export function sheetTag(look, label, columns) {
  const name = (look && look.label) || label || 'Master Page';
  const n = columns ? columns.count : look && look.columns > 1 ? look.columns : 1;
  return n > 1 ? `${name} · ${n} columns` : name;
}

/**
 * Where the PDF breaks a section's pages, from the page map (part 2).
 * `blocks` are the section's block ids in order. Returns the section's
 * first and last page (1-based, counted from the start of the PDF) and a
 * break before each block that starts a new page: { id, page, runsOn },
 * where runsOn is true when the block before it runs onto that page.
 * Blocks the map does not know yet (just typed) are passed over.
 */
export function sectionBreaks(map, sectionId, blocks) {
  if (!map) return null;
  const sec = (map.sections || []).find((s) => s.id === sectionId);
  const at = new Map((map.blocks || []).map((b) => [b.id, b]));
  let page = sec ? sec.page : null;
  let first = page;
  let prevEnd = null;
  let last = page;
  const breaks = [];
  for (const id of blocks) {
    const b = at.get(id);
    if (!b) continue;
    if (page == null) page = first = b.page;
    if (b.page > page) {
      breaks.push({ id, page: b.page, runsOn: prevEnd != null && prevEnd >= b.page });
      page = b.page;
    }
    prevEnd = b.end;
    last = Math.max(last || 0, b.end);
  }
  if (page == null) return null;
  return { first, last: Math.max(last || 0, page), breaks };
}

/** The number the PDF prints on a page (1-based), and the page count. */
export function pageNumbers(map, page) {
  const n = (map && map.numbers) || [];
  return { page: n[page - 1], count: n.length ? n[n.length - 1] : undefined };
}
