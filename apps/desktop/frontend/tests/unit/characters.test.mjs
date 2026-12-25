import test from 'node:test';
import assert from 'node:assert/strict';
import { cssSpacing, isSpacing, spacingFrom } from '../../src/charactermodel.js';
import { cleanFormat, formatFromForm, formFromFormat } from '../../src/paragraphmodel.js';
import { applyStyle } from '../../src/pastestyle.js';
import { SYMBOLS, symbolFace, UNSEEN, withRecent } from '../../src/symbolmodel.js';

test('letter spacing is kept in tenths of a point, within its limits', () => {
  assert.equal(spacingFrom('1.5'), 15);
  assert.equal(spacingFrom('0'), null);
  assert.equal(spacingFrom('21'), undefined);
  assert.equal(spacingFrom('wide'), undefined);
  assert.equal(isSpacing('-50'), true);
  assert.equal(isSpacing(0), false);
  assert.equal(cssSpacing('2px'), 15);
  assert.equal(cssSpacing('normal'), null);
});

test('a paste keeps raised text, small capitals and letter spacing', () => {
  const look = {};
  applyStyle(look, 'vertical-align: super; font-variant: small-caps; letter-spacing: .5pt');
  assert.deepEqual(look, { script: 'super', smallCaps: true, spacing: 5 });
});

test('a large first letter is 2 to 6 lines', () => {
  assert.deepEqual(cleanFormat({ drop_cap_lines: 3 }), { drop_cap_lines: 3 });
  assert.equal(cleanFormat({ drop_cap_lines: 7 }), null);
  const form = formFromFormat({ drop_cap_lines: 3 });
  assert.equal(form.drop_cap, '3');
  const values = { ...form, before: NaN, after: NaN, line: 1, start: 0, end: 0, by: 10, border_width: 0.5, border_padding: 1.5 };
  assert.deepEqual(formatFromForm(values).format, { drop_cap_lines: 3 });
  assert.equal(formatFromForm({ ...values, drop_cap: '0' }).format, null);
});

test('symbols: each once, those used last first', () => {
  const all = [...SYMBOLS.flatMap(([, list]) => list), ...UNSEEN].map(([s]) => s);
  assert.equal(new Set(all).size, all.length);
  assert.deepEqual(withRecent(['©', '৳', 'x'], '৳'), ['৳', '©']);
  assert.equal(all.reduce(withRecent, []).length, 16);
  assert.equal(symbolFace('\u00A0'), 'No-break space');
  assert.equal(symbolFace('৳'), '৳');
});
