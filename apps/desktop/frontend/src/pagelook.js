// Page view (part 1): how a section's sheet looks in the editor, worked out
// from the Master Page that Rust sends in DocState.page_looks. Pure
// functions, so they can be tested without a page.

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

/**
 * The pieces of one header or footer slot, in order. Text parts come out as
 * text; the page number and page count come out as fields the editor shows
 * as small marked samples.
 * @param {Array<{type: string, text?: string}>} parts
 * @param {{ title: string, sectionTitle: string|null, numbering: string }} ctx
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
        out.push({ kind: 'field', text: numberSample(ctx.numbering), tip: 'Page number: the PDF fills it in when it lays out the pages' });
        break;
      case 'page_count':
        out.push({ kind: 'field', text: 'N', tip: 'Number of pages: the PDF fills it in when it lays out the pages' });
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
  };
}

/** Label shown above a sheet: Master Page name, and columns if any. */
export function sheetTag(look, label, columns) {
  const name = (look && look.label) || label || 'Master Page';
  const n = columns ? columns.count : look && look.columns > 1 ? look.columns : 1;
  return n > 1 ? `${name} · ${n} columns` : name;
}
