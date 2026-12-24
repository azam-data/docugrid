// The spacing and indents of a paragraph, heading or list (Phase WP), without
// the window: `ParagraphFormat` of the app core (crates/docugrid-ast), kept
// the same way: only what is set, and null when all is automatic.

/** The limits of the app core. Indents are kept in tenths of a mm. */
const MAX_SPACE_PT = 200;
const MIN_LINE = 70;
const MAX_LINE = 400;
const MAX_INDENT_MM = 100;
const MAX_FIRST_MM = 50;

/** One press of "More indent", in tenths of a mm. */
const INDENT_STEP = 100;

/** Line spacings to pick from, in percent. */
export const LINE_SPACINGS = [100, 115, 150, 200, 250, 300];

/** The space that "Add space" gives, in points. */
const ADDED_SPACE_PT = 12;

export const FIRST_LINES = [
  ['none', 'As the rest'],
  ['first', 'Further in'],
  ['hanging', 'Hanging (the others further in)'],
];

const whole = (v, low, high) => Number.isInteger(v) && v >= low && v <= high;

/** `format` as the app core would keep it: what is unknown, out of its
 * limits or automatic left out; null when nothing is left. */
export function cleanFormat(format) {
  if (!format || typeof format !== 'object') return null;
  const out = {};
  for (const id of ['space_before_pt', 'space_after_pt']) if (whole(format[id], 0, MAX_SPACE_PT)) out[id] = format[id];
  if (whole(format.line_percent, MIN_LINE, MAX_LINE)) out.line_percent = format.line_percent;
  for (const id of ['indent_start_tenths_mm', 'indent_end_tenths_mm']) if (whole(format[id], 1, MAX_INDENT_MM * 10)) out[id] = format[id];
  const first = format.first_line_tenths_mm;
  if (first && whole(first, -MAX_FIRST_MM * 10, MAX_FIRST_MM * 10)) out.first_line_tenths_mm = first;
  return Object.keys(out).length ? out : null;
}

/** The same from the JSON a copied paragraph has with it. */
export function readFormat(json) {
  try {
    return cleanFormat(JSON.parse(json));
  } catch {
    return null;
  }
}

/** `format` with `change` made to it. */
export const withFormat = (format, change) => cleanFormat({ ...format, ...change });

/** `format` a step further in (`steps` 1) or out (-1). */
export function indentBy(format, steps) {
  const now = format?.indent_start_tenths_mm ?? 0;
  const next = Math.min(MAX_INDENT_MM * 10, Math.max(0, now + steps * INDENT_STEP));
  return withFormat(format, { indent_start_tenths_mm: next });
}

/** What `after` has other than `before`, as a change to make: a window
 * opened on several paragraphs leaves alone what was not touched. */
export function formatChange(before, after) {
  const keys = Object.keys({ ...before, ...after });
  return Object.fromEntries(keys.filter((k) => before?.[k] !== after?.[k]).map((k) => [k, after?.[k]]));
}

/** What the spacing menu offers for the space on one side (`space_before_pt`
 * or `space_after_pt`): add some, or take it away. Below a block there is
 * some of the report's own when nothing is set. */
export function spaceToggle(format, id) {
  const set = id === 'space_after_pt' ? format?.[id] !== 0 : format?.[id] > 0;
  return { set, change: { [id]: set ? 0 : ADDED_SPACE_PT } };
}

/** The format of paragraph `i` of the `count` a list with `format` turns
 * into: the space around the list goes to the first and the last. */
export function listPart(format, i, count) {
  return withFormat(format, {
    ...(i > 0 && { space_before_pt: undefined }),
    ...(i < count - 1 && { space_after_pt: undefined }),
  });
}

const mm = (tenths) => String((tenths ?? 0) / 10);

/** The values of the window's form; an empty box is automatic. */
export function formFromFormat(format) {
  const f = format ?? {};
  const first = f.first_line_tenths_mm ?? 0;
  return {
    before: String(f.space_before_pt ?? ''),
    after: String(f.space_after_pt ?? ''),
    line: String((f.line_percent ?? 100) / 100),
    start: mm(f.indent_start_tenths_mm),
    end: mm(f.indent_end_tenths_mm),
    special: first > 0 ? 'first' : first < 0 ? 'hanging' : 'none',
    by: mm(Math.abs(first) || 100),
  };
}

/** `{ format }` from the form's values (`read` of pageform.js: an empty box
 * is NaN), or `{ error }` in words. */
export function formatFromForm(values) {
  const space = (v) => (Number.isNaN(v) ? undefined : v);
  const tenths = (v) => Math.round(v * 10);
  const before = space(values.before);
  const after = space(values.after);
  if ([before, after].some((v) => v !== undefined && !whole(v, 0, MAX_SPACE_PT))) {
    return { error: `Space above and below must be whole points, 0 to ${MAX_SPACE_PT}, or empty for automatic.` };
  }
  const line = Math.round(values.line * 100);
  if (!whole(line, MIN_LINE, MAX_LINE)) return { error: 'Line spacing must be 0.7 to 4 lines.' };
  if (![values.start, values.end].every((v) => v >= 0 && v <= MAX_INDENT_MM)) return { error: `Indents must be 0 to ${MAX_INDENT_MM} mm.` };
  const special = values.special !== 'none';
  if (special && !(values.by > 0 && values.by <= MAX_FIRST_MM)) return { error: `The first line’s indent must be more than 0 and up to ${MAX_FIRST_MM} mm.` };
  return {
    format: cleanFormat({
      space_before_pt: before,
      space_after_pt: after,
      line_percent: line === 100 ? undefined : line,
      indent_start_tenths_mm: tenths(values.start),
      indent_end_tenths_mm: tenths(values.end),
      first_line_tenths_mm: special ? tenths(values.by) * (values.special === 'hanging' ? -1 : 1) : 0,
    }),
  };
}

/** The classic editor's look of `format`, as CSS. `inset` is the room that
 * the paragraph's style has at the start, in px. */
export function formatCss(format, inset = 0) {
  const f = format ?? {};
  const css = [];
  if (f.space_before_pt !== undefined) css.push(`margin-top: ${f.space_before_pt}pt`);
  if (f.space_after_pt !== undefined) css.push(`margin-bottom: ${f.space_after_pt}pt`);
  if (f.line_percent) css.push(`line-height: calc(var(--dg-line-height, 1.364) * ${f.line_percent / 100})`);
  if (f.indent_start_tenths_mm) css.push(`margin-inline-start: ${mm(f.indent_start_tenths_mm)}mm`);
  if (f.indent_end_tenths_mm) css.push(`margin-inline-end: ${mm(f.indent_end_tenths_mm)}mm`);
  const first = f.first_line_tenths_mm;
  if (first) css.push(`text-indent: ${mm(first)}mm`);
  if (first < 0) css.push(`padding-inline-start: calc(${inset}px + ${mm(-first)}mm)`);
  return css.join('; ');
}
