// The report's own styles (Phase 12): how they add up with what a paragraph
// and its words set, as in crates/docugrid-ast/src/style.rs.
import assert from 'node:assert/strict';
import test from 'node:test';
import { alignAttrs, carryStyle, formatToShow, formFromStyle, ownFormatCss, shownAlign, shownFormat, shownMarks, styleFromForm, styleParts, stylesByName, stylesCss } from '../../src/ownstylesmodel.js';
import { cleanFormat } from '../../src/paragraphmodel.js';

const styles = {
  key: {
    name: 'Key',
    kind: 'paragraph',
    align: 'center',
    text: { bold: true, color: '#112233', size_half_pt: 30 },
    format: { space_before_pt: 12, indent_start_tenths_mm: 100, keep_with_next: true },
  },
  term: { name: 'Term', kind: 'character', text: { bold: true, italic: true } },
  aside: { name: 'aside', kind: 'paragraph' },
};

test('a paragraph shows its own format over its style’s, part by part', () => {
  assert.deepEqual(shownFormat({ style: 'key' }, styles), styles.key.format);
  assert.deepEqual(shownFormat({ style: 'key', first_line_tenths_mm: 50 }, styles), { space_before_pt: 12, first_line_tenths_mm: 50, keep_with_next: true });
  assert.deepEqual(shownFormat({ style: 'key', not_from_style: ['indents', 'page_flow'] }, styles), { space_before_pt: 12 });
  // A style that is gone, or is for words, says nothing.
  for (const style of ['gone', 'term']) assert.deepEqual(shownFormat({ style, line_percent: 150 }, styles), { line_percent: 150 });
  assert.equal(shownFormat(null, styles), null);
});

test('only what differs from the style is kept, and shows again as asked', () => {
  const format = { style: 'key' };
  for (const [want, kept] of [
    [styles.key.format, format],
    [{ ...styles.key.format, line_percent: 150 }, { style: 'key', line_percent: 150 }],
    [{ space_before_pt: 12, indent_start_tenths_mm: 200, keep_with_next: true }, { style: 'key', indent_start_tenths_mm: 200 }],
    [{ space_before_pt: 12 }, { style: 'key', not_from_style: ['indents', 'page_flow'] }],
    [null, { style: 'key', not_from_style: ['space_before', 'indents', 'page_flow'] }],
  ]) {
    assert.deepEqual(formatToShow(want, format, styles), kept);
    assert.deepEqual(shownFormat(kept, styles), want);
  }
  assert.deepEqual(formatToShow({ line_percent: 150 }, null, styles), { line_percent: 150 });
  // What the paragraph kept apart from its style stays so.
  assert.deepEqual(formatToShow(styles.key.format, { style: 'key', not_from_style: ['align'] }, styles), { style: 'key', not_from_style: ['align'] });
});

test('a paragraph can stand at the start in a centred style', () => {
  const start = alignAttrs('start', { style: 'key' }, styles);
  assert.deepEqual(start, { align: 'start', format: { style: 'key', not_from_style: ['align'] } });
  assert.deepEqual(alignAttrs('end', start.format, styles), { align: 'end', format: { style: 'key' } });
  assert.deepEqual(alignAttrs('start', null, styles), { align: 'start', format: null });
  assert.equal(shownAlign({ align: 'start', format: { style: 'key' } }, styles), 'center');
  assert.equal(shownAlign(start, styles), 'start');
  assert.equal(shownAlign({ align: 'end', format: { style: 'key' } }, styles), 'end');
});

test('bold turns over from style to style to words', () => {
  assert.deepEqual(shownMarks({}, { style: 'key' }, styles), styles.key.text);
  assert.equal(shownMarks({ bold: true }, { style: 'key' }, styles).bold, undefined);
  assert.deepEqual(shownMarks({ style: 'term', color: '#445566' }, { style: 'key' }, styles), { italic: true, color: '#445566', size_half_pt: 30 });
  assert.deepEqual(shownMarks({ style: 'term', bold: true }, null, styles), { italic: true });
});

test('the form gives back the style it was filled from', () => {
  const typed = (style) => {
    const v = formFromStyle(style);
    const number = (s) => (s === '' ? NaN : Number(s));
    return { ...v, size: number(v.size), spacing: number(v.spacing) };
  };
  for (const id of ['key', 'term']) {
    const { style } = styleFromForm(typed(styles[id]), styles[id], styles[id].format);
    assert.deepEqual(style, styles[id]);
  }
  const from = { ...typed(styles.key) };
  assert.match(styleFromForm({ ...from, name: ' ' }, styles.key).error, /name/);
  assert.match(styleFromForm({ ...from, size: 0.4 }, styles.key).error, /size/);
  assert.match(styleFromForm({ ...from, spacing: 21 }, styles.key).error, /letters/);
});

test('styles go in the box by name, and in the classic editor as CSS', () => {
  assert.deepEqual(stylesByName(styles, 'paragraph').map(([id]) => id), ['aside', 'key']);
  assert.deepEqual(stylesByName(undefined, 'paragraph'), []);
  const css = stylesCss(styles);
  assert.match(css, /#editor \.doc-block\[data-own-style="key"\] \{ font-weight: 700; color: #112233; font-size: 15pt; margin-top: 12pt/);
  assert.match(css, /#editor \.align-start\.doc-block\[data-own-style="key"\] \{ text-align: center \}/);
  assert.match(css, /#editor span\[data-own-style="term"\] em \{ font-style: normal \}/);
  assert.equal(ownFormatCss({ style: 'key', not_from_style: ['shading'], line_percent: 100 }).startsWith('background: none; line-height'), true);
});

test('a format keeps the style it names, and only parts there are', () => {
  assert.deepEqual(cleanFormat({ style: 'key', not_from_style: ['tabs', 'nonsense', 'align'] }), { style: 'key', not_from_style: ['align', 'tabs'] });
  assert.equal(cleanFormat({ style: 'no spaces', not_from_style: ['tabs'] }), null);
});

test('what one document changes of a style is said in words', () => {
  assert.deepEqual(styleParts(undefined), []);
  const change = { text: { color: '#445566', size_half_pt: 20 }, not_from_file: ['bold'], format: { space_after_pt: 6, not_from_style: ['indents', 'align'] } };
  assert.deepEqual(styleParts(change), ['bold', 'text colour', 'size', 'alignment', 'space below', 'indents']);
});

test('going to another scope takes along only what was changed in the window', () => {
  const file = { name: 'Key', kind: 'paragraph', text: { bold: true, color: '#112233' }, align: 'center', format: { space_before_pt: 12, space_after_pt: 4 } };
  const here = { ...file, text: { color: '#445566' }, align: 'start', format: { space_before_pt: 12, line_percent: 150 } };
  // The size is new and the space above is gone; the rest is the document's own.
  const now = { ...here, text: { color: '#445566', size_half_pt: 30 }, format: { line_percent: 150 } };
  assert.deepEqual(carryStyle(now, here, file), { ...file, text: { bold: true, color: '#112233', size_half_pt: 30 }, format: { space_after_pt: 4 } });
  assert.deepEqual(carryStyle(here, here, file), file);
});
