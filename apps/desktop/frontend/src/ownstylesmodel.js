// The report's own styles (Phase 12), without the window: how a style and
// what a paragraph sets itself add up, the way the app core adds them
// (crates/docugrid-ast/src/style.rs), the form of the Styles window, and the
// styles as CSS for the classic editor.
import { isSpacing } from './charactermodel.js';
import { cssFontList } from './fontlist.js';
import { cleanFormat, formatCss } from './paragraphmodel.js';

/** The parts of a paragraph's format that come from its style, or else from
 * the paragraph, as a whole (`FormatPart` in the app core). `align` is one
 * too; it is not in the format. */
const PARTS = {
  space_before: ['space_before_pt'],
  space_after: ['space_after_pt'],
  line_spacing: ['line_percent'],
  indents: ['indent_start_tenths_mm', 'indent_end_tenths_mm', 'first_line_tenths_mm'],
  tabs: ['tabs'],
  page_flow: ['keep_with_next', 'keep_together', 'page_break_before', 'allow_lone_lines'],
  border: ['border'],
  shading: ['shading'],
  line_numbers: ['no_line_numbers'],
  hyphenation: ['no_hyphenation'],
  drop_cap: ['drop_cap_lines'],
};

/** The marks that turn over what a style says, as in Word. */
export const TOGGLES = ['bold', 'italic', 'underline', 'strike', 'small_caps'];

export const ALIGNS = [
  ['start', 'At the start'],
  ['center', 'Centred'],
  ['end', 'At the end'],
  ['justify', 'Justified'],
];

const same = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
const pickKeys = (from, keys) => Object.fromEntries(keys.filter((k) => from?.[k] !== undefined).map((k) => [k, from[k]]));

/** The style of `kind` with this id, or null. */
export function styleOf(styles, id, kind) {
  const style = id ? styles?.[id] : null;
  return style?.kind === kind ? style : null;
}

/** The paragraph style that a block's `format` names, or null. */
export const paragraphStyle = (format, styles) => styleOf(styles, format?.style, 'paragraph');

/** The styles of `kind` as `[id, style]`, by name. */
export function stylesByName(styles, kind) {
  return Object.entries(styles ?? {})
    .filter(([, s]) => s.kind === kind)
    .sort(([, a], [, b]) => a.name.localeCompare(b.name));
}

/** `format` without its style: only what the paragraph sets. */
export function withoutStyle(format) {
  const { style, not_from_style, ...own } = format ?? {};
  return cleanFormat(own);
}

/** All of a paragraph's format as it shows: its own over its style's. */
export function shownFormat(format, styles) {
  const own = withoutStyle(format) ?? {};
  const base = paragraphStyle(format, styles)?.format;
  if (!base) return cleanFormat(own);
  const out = {};
  for (const [part, keys] of Object.entries(PARTS)) {
    const mine = pickKeys(own, keys);
    const itself = Object.keys(mine).length > 0 || format.not_from_style?.includes(part);
    Object.assign(out, itself ? mine : pickKeys(base, keys));
  }
  return cleanFormat(out);
}

/** The format to keep so that a paragraph in the style of `format` shows as
 * `shown`: only what differs from the style. */
export function formatToShow(shown, format, styles) {
  const style = paragraphStyle(format, styles);
  if (!style) return cleanFormat(shown);
  const base = cleanFormat(style.format) ?? {};
  const want = cleanFormat(shown) ?? {};
  const out = { style: format.style };
  const apart = format.not_from_style?.includes('align') ? ['align'] : [];
  for (const [part, keys] of Object.entries(PARTS)) {
    const mine = pickKeys(want, keys);
    if (keys.every((k) => same(want[k], base[k]))) continue;
    if (Object.keys(mine).length) Object.assign(out, mine);
    else apart.push(part);
  }
  if (apart.length) out.not_from_style = apart;
  return cleanFormat(out);
}

/** How a paragraph or heading with these attributes stands: as it says, or
 * else as its style does. */
export function shownAlign({ align, format }, styles) {
  if (align !== 'start' || format?.not_from_style?.includes('align')) return align;
  return paragraphStyle(format, styles)?.align ?? 'start';
}

/** `{ align, format }` for a paragraph that is to stand as `align` says. */
export function alignAttrs(align, format, styles) {
  const style = paragraphStyle(format, styles);
  if (!style) return { align, format };
  const apart = (format.not_from_style ?? []).filter((p) => p !== 'align');
  if (align === 'start' && (style.align ?? 'start') !== 'start') apart.push('align');
  return { align, format: cleanFormat({ ...format, not_from_style: apart }) };
}

/** The look `marks` (as in the document) on text that looks as `base`. */
export function marksOver(marks, base) {
  const out = { ...base, ...marks };
  for (const k of TOGGLES) {
    if (Boolean(marks?.[k]) !== Boolean(base?.[k])) out[k] = true;
    else delete out[k];
  }
  return out;
}

/** How words with `marks` in a paragraph with `format` show. */
export function shownMarks(marks, format, styles) {
  const { style, ...own } = marks ?? {};
  const words = marksOver(own, styleOf(styles, style, 'character')?.text);
  return marksOver(words, paragraphStyle(format, styles)?.text);
}

/** The keys of a style's text that the Styles window sets. */
const TEXT_KEYS = [...TOGGLES, 'color', 'highlight', 'font', 'size_half_pt', 'script', 'letter_spacing_tenths_pt'];

/** A look with only what a style can have. */
export const styleText = (marks) => pickKeys(marks, TEXT_KEYS);

/** The values of the window's form for `style`. */
export function formFromStyle(style) {
  const t = style.text ?? {};
  return {
    name: style.name ?? '',
    font: t.font ?? '',
    size: t.size_half_pt ? String(t.size_half_pt / 2) : '',
    spacing: t.letter_spacing_tenths_pt ? String(t.letter_spacing_tenths_pt / 10) : '',
    colored: t.color !== undefined,
    color: t.color ?? '#1F2328',
    highlighted: t.highlight !== undefined,
    highlight: t.highlight ?? '#FFF3A3',
    align: style.align ?? 'start',
    ...Object.fromEntries(TOGGLES.map((k) => [k, t[k] === true])),
  };
}

/** `{ style }` from the form's values (an empty number is NaN), or
 * `{ error }`. `old` is the style before, `format` a paragraph's. */
export function styleFromForm(values, old, format) {
  const name = values.name.trim();
  if (!name || name.length > 80) return { error: 'Give the style a name, up to 80 letters.' };
  const size = Math.round(values.size * 2);
  if (!Number.isNaN(size) && !(size >= 2 && size <= 1638)) return { error: 'The size must be 1 to 819 points, or empty for the usual size.' };
  const spacing = Math.round(values.spacing * 10);
  if (spacing && !isSpacing(spacing)) return { error: 'The space between letters must be -5 to 20 points.' };
  const text = {
    ...Object.fromEntries(TOGGLES.filter((k) => values[k]).map((k) => [k, true])),
    ...(values.colored && { color: values.color.toUpperCase() }),
    ...(values.highlighted && { highlight: values.highlight.toUpperCase() }),
    ...(values.font && { font: values.font }),
    ...(size && { size_half_pt: size }),
    ...(spacing && { letter_spacing_tenths_pt: spacing }),
    // The window doesn't show it.
    ...pickKeys(old.text, ['script']),
  };
  const style = { name, kind: old.kind, text };
  if (old.kind === 'paragraph') {
    if (values.align !== 'start') style.align = values.align;
    if (format) style.format = format;
  }
  return { style };
}

// ---------------------------------------------------------------- one document's changes

const PART_WORDS = {
  bold: 'bold',
  italic: 'italic',
  underline: 'underline',
  strike: 'strike-through',
  small_caps: 'small capitals',
  color: 'text colour',
  highlight: 'highlight',
  font: 'font',
  size: 'size',
  script: 'raised or lowered text',
  letter_spacing: 'letter spacing',
  align: 'alignment',
  space_before: 'space above',
  space_after: 'space below',
  line_spacing: 'line spacing',
  indents: 'indents',
  tabs: 'tab stops',
  page_flow: 'page flow',
  border: 'border',
  shading: 'shading',
  line_numbers: 'line numbers',
  hyphenation: 'hyphenation',
  drop_cap: 'large first letter',
};

/** The parts of a style that one document changes for itself (Phase MD:
 * `StyleChange` in the app core), in words. */
export function styleParts(change) {
  if (!change) return [];
  const { text = {}, not_from_file = [], align, format = {} } = change;
  const parts = new Set([...Object.keys(text).map((k) => ({ size_half_pt: 'size', letter_spacing_tenths_pt: 'letter_spacing' })[k] ?? k), ...not_from_file, ...(format.not_from_style ?? [])]);
  if (align) parts.add('align');
  for (const [part, keys] of Object.entries(PARTS)) if (keys.some((k) => format[k] !== undefined)) parts.add(part);
  return Object.keys(PART_WORDS)
    .filter((p) => parts.has(p))
    .map((p) => PART_WORDS[p]);
}

/** A style in the window after going to another scope: `next`, that scope's,
 * with what was changed in the window since it showed `before`. */
export function carryStyle(now, before, next) {
  const over = (a, b, c, groups) => Object.assign({}, ...groups.map((keys) => pickKeys(keys.every((k) => same(a?.[k], b?.[k])) ? c : a, keys)));
  return {
    ...next,
    text: over(now.text, before.text, next.text, TEXT_KEYS.map((k) => [k])),
    align: same(now.align ?? 'start', before.align ?? 'start') ? next.align : (now.align ?? 'start'),
    format: over(now.format, before.format, next.format, Object.values(PARTS)),
  };
}

// ---------------------------------------------------------------- the classic editor

/** `text` of a style as CSS. A highlight is for words only. */
function textCss(text, words) {
  const t = text ?? {};
  const css = [];
  const lines = [t.underline && 'underline', t.strike && 'line-through'].filter(Boolean);
  if (t.bold) css.push('font-weight: 700');
  if (t.italic) css.push('font-style: italic');
  if (lines.length) css.push(`text-decoration: ${lines.join(' ')}`);
  if (t.small_caps) css.push('font-variant-caps: small-caps');
  if (t.color) css.push(`color: ${t.color}`);
  if (t.highlight && words) css.push(`background-color: ${t.highlight}`);
  if (t.font) css.push(`font-family: ${cssFontList(t.font)}`);
  if (t.size_half_pt) css.push(`font-size: ${t.size_half_pt / 2}pt`);
  if (t.letter_spacing_tenths_pt) css.push(`letter-spacing: ${t.letter_spacing_tenths_pt / 10}pt`);
  return css;
}

/** The rules that show the styles in the classic editor. What a paragraph
 * or its words set themselves comes over them. The values were checked by
 * the app core; ids are letters, digits, `_` and `-`. */
export function stylesCss(styles) {
  const rules = [];
  const add = (selector, css) => css.length && rules.push(`#editor ${selector} { ${css.join('; ')} }`);
  for (const [id, s] of Object.entries(styles ?? {})) {
    const words = s.kind === 'character';
    const at = `${words ? 'span' : '.doc-block'}[data-own-style="${id}"]`;
    add(at, [...textCss(s.text, words), formatCss(s.format)].filter(Boolean));
    if (s.align && s.align !== 'start') add(`.align-start${at}`, [`text-align: ${s.align}`]);
    if (s.text?.bold) add(`${at} strong`, ['font-weight: 400']);
    if (s.text?.italic) add(`${at} em`, ['font-style: normal']);
  }
  return rules.join('\n');
}

/** What undoes a style's parts on a paragraph that keeps its own. */
const APART_CSS = {
  align: 'text-align: start',
  indents: 'margin-inline: 0; padding-inline-start: 0; text-indent: 0',
  line_spacing: 'line-height: var(--dg-line-height, 1.364)',
  border: 'border: none',
  shading: 'background: none',
};

/** The CSS of a block's own format in the classic editor, over its style's. */
export function ownFormatCss(format, inset = 0) {
  const apart = (format.not_from_style ?? []).map((p) => APART_CSS[p]).filter(Boolean);
  return [...apart, formatCss(format, inset)].filter(Boolean).join('; ');
}
