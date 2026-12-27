// The spacing, indents, tab stops, page flow, border and shading of a
// paragraph, heading or list (Phase WP), without the window: `ParagraphFormat` of the app core (crates/docugrid-ast), kept
// the same way: only what is set, and null when all is automatic.
import { lengthText, limitsText, snapped } from './unitsmodel.js';

/** The limits of the app core. Indents are kept in tenths of a mm. */
const MAX_SPACE_PT = 200;
const MIN_LINE = 70;
const MAX_LINE = 400;
const MAX_INDENT_MM = 100;
const MAX_FIRST_MM = 50;
const MAX_TABS = 20;
const MAX_TAB_MM = 500;

/** How the text after a tab stands at its stop, as `[value, words]`; in
 * right-to-left text the start is the right. */
export function tabAligns(rtl = false) {
  return [
    ['start', rtl ? 'Right' : 'Left'],
    ['center', 'Centre'],
    ['end', rtl ? 'Left' : 'Right'],
    ['decimal', 'Decimal point'],
  ];
}

export const TAB_LEADERS = [
  ['none', 'None'],
  ['dots', 'Dots ……'],
  ['dashes', 'Dashes ----'],
  ['line', 'Line ____'],
];

/** The ways a block flows from page to page, as `[key, words]`; the last
 * is kept the other way round in the file (`allow_lone_lines`). */
export const FLOWS = [
  ['keep_with_next', 'Keep with next'],
  ['keep_together', 'Keep lines together'],
  ['page_break_before', 'Start on a new page'],
  ['no_lone_lines', 'No single lines at a page’s top or foot'],
];

/** How a border's lines are drawn, as `[value, words]`. */
export const BORDER_STYLES = [
  ['solid', 'Solid'],
  ['dashed', 'Dashed'],
  ['dotted', 'Dotted'],
  ['double', 'Double'],
];

/** A border's edges, as `[key, words]`; the start is the right in Arabic. */
export function borderEdges(rtl = false) {
  return [
    ['top', 'Top'],
    ['bottom', 'Bottom'],
    ['start', rtl ? 'Right' : 'Left'],
    ['end', rtl ? 'Left' : 'Right'],
  ];
}

const EDGES = ['top', 'bottom', 'start', 'end'];
const isColor = (c) => typeof c === 'string' && /^#[0-9a-fA-F]{6}$/.test(c);

/** A border as the app core keeps it, or undefined without an edge. */
export function cleanBorder(b) {
  if (!b || typeof b !== 'object' || !EDGES.some((e) => b[e] === true)) return undefined;
  const out = {};
  for (const e of EDGES) if (b[e] === true) out[e] = true;
  if (BORDER_STYLES.some(([v]) => v === b.style) && b.style !== 'solid') out.style = b.style;
  out.width_tenths_pt = whole(b.width_tenths_pt, 2, 60) ? b.width_tenths_pt : 5;
  if (isColor(b.color)) out.color = b.color.toUpperCase();
  if (whole(b.padding_tenths_mm, 1, 100)) out.padding_tenths_mm = b.padding_tenths_mm;
  return out;
}

/** A divider line: an empty paragraph's bottom edge. */
export const DIVIDER = { border: { bottom: true, width_tenths_pt: 10 } };

/** How tall a large first letter is, as `[lines, words]`; 0 for none. */
export const DROP_CAPS = [[0, 'None'], ...[2, 3, 4, 5, 6].map((n) => [n, `${n} lines`])];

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

/** The id of a style of the report's own (Phase 12), and the parts of a
 * format that a paragraph can keep apart from its style (`FormatPart`). */
export const isStyleId = (id) => typeof id === 'string' && /^[A-Za-z0-9_-]{1,64}$/.test(id);
const FORMAT_PARTS = ['align', 'space_before', 'space_after', 'line_spacing', 'indents', 'tabs', 'page_flow', 'border', 'shading', 'line_numbers', 'hyphenation', 'drop_cap'];

const whole = (v, low, high) => Number.isInteger(v) && v >= low && v <= high;

/** `format` as the app core would keep it: what is unknown, out of its
 * limits or automatic left out; null when nothing is left. */
export function cleanFormat(format) {
  if (!format || typeof format !== 'object') return null;
  const out = {};
  if (isStyleId(format.style)) {
    out.style = format.style;
    const apart = FORMAT_PARTS.filter((p) => Array.isArray(format.not_from_style) && format.not_from_style.includes(p));
    if (apart.length) out.not_from_style = apart;
  }
  for (const id of ['space_before_pt', 'space_after_pt']) if (whole(format[id], 0, MAX_SPACE_PT)) out[id] = format[id];
  if (whole(format.line_percent, MIN_LINE, MAX_LINE)) out.line_percent = format.line_percent;
  for (const id of ['indent_start_tenths_mm', 'indent_end_tenths_mm']) if (whole(format[id], 1, MAX_INDENT_MM * 10)) out[id] = format[id];
  const first = format.first_line_tenths_mm;
  if (first && whole(first, -MAX_FIRST_MM * 10, MAX_FIRST_MM * 10)) out.first_line_tenths_mm = first;
  const tabs = cleanTabs(format.tabs);
  if (tabs.length) out.tabs = tabs;
  for (const id of ['keep_with_next', 'keep_together', 'page_break_before', 'allow_lone_lines', 'no_line_numbers', 'no_hyphenation']) if (format[id] === true) out[id] = true;
  if (whole(format.drop_cap_lines, 2, 6)) out.drop_cap_lines = format.drop_cap_lines;
  const border = cleanBorder(format.border);
  if (border) out.border = border;
  if (isColor(format.shading)) out.shading = format.shading.toUpperCase();
  return Object.keys(out).length ? out : null;
}

/** Tab stops as the app core keeps them: in order, one a place, defaults
 * left out, at most 20. */
export function cleanTabs(tabs) {
  if (!Array.isArray(tabs)) return [];
  const aligns = tabAligns().map(([v]) => v);
  const leaders = TAB_LEADERS.map(([v]) => v);
  const byPlace = new Map();
  for (const t of tabs) {
    if (!t || !whole(t.at_tenths_mm, 1, MAX_TAB_MM * 10)) continue;
    const stop = { at_tenths_mm: t.at_tenths_mm };
    if (aligns.includes(t.align) && t.align !== 'start') stop.align = t.align;
    if (leaders.includes(t.leader) && t.leader !== 'none') stop.leader = t.leader;
    byPlace.set(t.at_tenths_mm, stop);
  }
  return [...byPlace.values()].sort((a, b) => a.at_tenths_mm - b.at_tenths_mm).slice(0, MAX_TABS);
}

/** `format` with a stop at `at` (tenths of a mm) of the kind `align`; a
 * stop there already is replaced. */
export function addTab(format, at, align = 'start', leader = 'none') {
  const tabs = (format?.tabs ?? []).filter((t) => t.at_tenths_mm !== at);
  return withFormat(format, { tabs: [...tabs, { at_tenths_mm: at, align, leader }] });
}

/** `format` without its stop at `at`. */
export const removeTab = (format, at) => withFormat(format, { tabs: (format?.tabs ?? []).filter((t) => t.at_tenths_mm !== at) });

/** `format` with its stop at `from` moved to `to`, which takes the place of
 * one there. */
export function moveTab(format, from, to) {
  const stop = (format?.tabs ?? []).find((t) => t.at_tenths_mm === from);
  if (!stop || from === to) return cleanFormat(format);
  return addTab(removeTab(format, from), to, stop.align, stop.leader);
}

/** A place on the ruler, `mm` from the column's start, as a stop's place:
 * to the nearest step of `unit`, within the limits. */
export function rulerPlace(mm, unit = 'mm') {
  const tenths = Math.round(snapped(mm, unit) * 10);
  return Math.min(MAX_TAB_MM * 10, Math.max(5, tenths));
}

/** The window's rows of tab stops from the stops. */
export const tabRows = (format) =>
  (format?.tabs ?? []).map((t) => ({ mm: String(t.at_tenths_mm / 10), align: t.align ?? 'start', leader: t.leader ?? 'none' }));

/** `{ tabs }` from the window's rows (`mm` a number or as
 * typed), or `{ error }` with lengths in `unit`. */
export function tabsFromRows(rows, unit = 'mm') {
  const tabs = [];
  for (const r of rows) {
    if (String(r.mm).trim() === '') continue;
    const mm = Number(r.mm);
    if (!(mm > 0 && mm <= MAX_TAB_MM)) return { error: `A tab stop must be more than 0 and up to ${lengthText(MAX_TAB_MM, unit)} from the column’s start.` };
    tabs.push({ at_tenths_mm: Math.round(mm * 10), align: r.align, leader: r.leader });
  }
  if (new Set(tabs.map((t) => t.at_tenths_mm)).size < tabs.length) return { error: 'Two tab stops are in the same place.' };
  if (tabs.length > MAX_TABS) return { error: `A paragraph has at most ${MAX_TABS} tab stops.` };
  return { tabs: cleanTabs(tabs) };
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
  const same = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
  return Object.fromEntries(keys.filter((k) => !same(before?.[k], after?.[k])).map((k) => [k, after?.[k]]));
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
    keep_with_next: f.keep_with_next === true,
    keep_together: f.keep_together === true,
    page_break_before: f.page_break_before === true,
    no_lone_lines: f.allow_lone_lines !== true,
    no_line_numbers: f.no_line_numbers === true,
    no_hyphenation: f.no_hyphenation === true,
    ...Object.fromEntries(EDGES.map((e) => [`edge_${e}`, f.border?.[e] === true])),
    border_style: f.border?.style ?? 'solid',
    border_width: String((f.border?.width_tenths_pt ?? 5) / 10),
    border_color: f.border?.color ?? '#1F2328',
    border_padding: mm(f.border ? (f.border.padding_tenths_mm ?? 0) : 15),
    drop_cap: String(f.drop_cap_lines ?? 0),
    shaded: f.shading !== undefined,
    shading: f.shading ?? '#EEF3F8',
  };
}

/** `{ border, shading }` from the form's values, or `{ error }`. */
function boxFromForm(values, unit) {
  const width = Math.round(values.border_width * 10);
  const padding = Math.round(values.border_padding * 10);
  const any = EDGES.some((e) => values[`edge_${e}`]);
  if (any && !whole(width, 2, 60)) return { error: 'A border must be 0.2 to 6 points thick.' };
  if (any && !whole(padding, 0, 100)) return { error: `A border must be ${limitsText(0, 10, unit)} from the text.` };
  const border = any
    ? cleanBorder({
        ...Object.fromEntries(EDGES.map((e) => [e, values[`edge_${e}`] === true])),
        style: values.border_style,
        width_tenths_pt: width,
        color: values.border_color,
        padding_tenths_mm: padding,
      })
    : undefined;
  return { border, shading: values.shaded ? values.shading : undefined };
}

/** `{ format }` from the form's values (`read` of pageform.js: an empty box
 * is NaN), or `{ error }` in words, with lengths in `unit`. */
export function formatFromForm(values, unit = 'mm') {
  const space = (v) => (Number.isNaN(v) ? undefined : v);
  const tenths = (v) => Math.round(v * 10);
  const before = space(values.before);
  const after = space(values.after);
  if ([before, after].some((v) => v !== undefined && !whole(v, 0, MAX_SPACE_PT))) {
    return { error: `Space above and below must be whole points, 0 to ${MAX_SPACE_PT}, or empty for automatic.` };
  }
  const line = Math.round(values.line * 100);
  if (!whole(line, MIN_LINE, MAX_LINE)) return { error: 'Line spacing must be 0.7 to 4 lines.' };
  if (![values.start, values.end].every((v) => v >= 0 && v <= MAX_INDENT_MM)) return { error: `Indents must be ${limitsText(0, MAX_INDENT_MM, unit)}.` };
  const special = values.special !== 'none';
  if (special && !(values.by > 0 && values.by <= MAX_FIRST_MM)) return { error: `The first line’s indent must be more than 0 and up to ${lengthText(MAX_FIRST_MM, unit)}.` };
  const tabs = tabsFromRows(values.tabs ?? [], unit);
  if (tabs.error) return tabs;
  const box = boxFromForm(values, unit);
  if (box.error) return box;
  return {
    format: cleanFormat({
      ...box,
      no_line_numbers: values.no_line_numbers,
      no_hyphenation: values.no_hyphenation,
      drop_cap_lines: Number(values.drop_cap ?? 0),
      tabs: tabs.tabs,
      keep_with_next: values.keep_with_next,
      keep_together: values.keep_together,
      page_break_before: values.page_break_before,
      allow_lone_lines: values.no_lone_lines === false,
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
  if (f.page_break_before) css.push('border-top: 1px dashed var(--dg-page-break, #b8bec6)');
  const b = f.border;
  if (b) {
    const style = b.style ?? 'solid';
    // Double needs 3px or more to show as two lines.
    const px = Math.max(1, Math.round((b.width_tenths_pt / 10) * (4 / 3) * (style === 'double' ? 3 : 1)));
    const line = `${px}px ${style} ${b.color ?? 'currentColor'}`;
    const pad = `${mm(b.padding_tenths_mm ?? 0)}mm`;
    for (const [edge, side] of [['top', 'top'], ['bottom', 'bottom'], ['start', 'inline-start'], ['end', 'inline-end']]) {
      if (b[edge]) css.push(`border-${side}: ${line}`, `padding-${side}: ${pad}`);
    }
  }
  // Used by app.css on the first letter.
  if (f.drop_cap_lines) css.push(`--dg-drop-cap: ${f.drop_cap_lines}`);
  if (f.shading) css.push(`background: ${f.shading}`);
  return css.join('; ');
}
