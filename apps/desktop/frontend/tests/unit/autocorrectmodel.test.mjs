// Unit tests for AutoCorrect: quotes, dashes and the user's replacements.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { corrections, replacementLines, replacementsFrom } from '../../src/autocorrectmodel.js';

const ALL = { quotes: true, dashes: true, replacements: [] };

/** Types `text` a letter at a time, each correction made as it comes. */
function type(text, settings = {}, arabic = false) {
  let out = '';
  for (const letter of text) {
    out += letter;
    for (const { start, end, put } of corrections(out, { ...ALL, ...settings }, arabic).reverse()) out = out.slice(0, start) + put + out.slice(end);
  }
  return out;
}

test('quotes open and close', () => {
  assert.equal(type('"Yes," the bank\'s "own" (\'net\') rate'), '“Yes,” the bank’s “own” (‘net’) rate');
  assert.equal(type('He said "it is \'fine\'" and \'"quoted" twice\''), 'He said “it is ‘fine’” and ‘“quoted” twice’');
  assert.equal(type('"আমানত" ও \'ঋণ\''), '“আমানত” ও ‘ঋণ’');
  // After a live value or a footnote it closes.
  assert.equal(type('"rose to \ufffc"'), '“rose to \ufffc”');
  assert.equal(type('say "" now'), 'say “” now');
  assert.equal(type('"a" \'b\'', { quotes: false }), '"a" \'b\'');
});

test('Arabic quotes go the other way round', () => {
  assert.equal(type('قال "نعم" ثم'), 'قال ”نعم“ ثم');
  assert.equal(type('"نعم"', {}, true), '”نعم“');
  assert.equal(type('قال "\'نعم\'"'), 'قال ”’نعم‘“');
  // An English sentence in an Arabic paragraph.
  assert.equal(type('He said "yes"', {}, true), 'He said “yes”');
});

test('hyphens become dashes between words and numbers only', () => {
  assert.equal(type('Total - net -- of tax'), 'Total – net – of tax');
  assert.equal(type('the rate--as before--rose'), 'the rate—as before—rose');
  assert.equal(type('pages 10--20'), 'pages 10–20');
  assert.equal(type('ঋণ--আমানত'), 'ঋণ—আমানত');
  for (const same of ['well-known', '- item', '-- x', 'run --help', 'a---b', 'x --- y', '2020-2025', '-5']) assert.equal(type(same), same);
  assert.equal(type('a - b--c', { dashes: false }), 'a - b--c');
});

test('own replacements are made at the end of the word', () => {
  const replacements = [
    { typed: 'bb', put: 'Bangladesh Bank' },
    { typed: 'BRPD', put: 'Banking Regulation' },
    { typed: 'a bb', put: 'the central bank' },
    { typed: 'বিবি', put: 'বাংলাদেশ ব্যাংক' },
    { typed: 'npl', put: 'non-performing loan' },
    { typed: '->', put: '→' },
  ];
  const own = (text) => type(text, { replacements });
  assert.equal(own('bb'), 'bb', 'not before the word ends');
  assert.equal(own('bb and (bb), "bb" by bb.'), 'Bangladesh Bank and (Bangladesh Bank), “Bangladesh Bank” by Bangladesh Bank.');
  assert.equal(own("bb's rule"), 'Bangladesh Bank’s rule');
  assert.equal(own('Npl ratio, NPL ratio, brpd '), 'Non-performing loan ratio, NPL ratio, brpd ');
  assert.equal(own('abb xbb info@bb www.bb '), 'abb xbb info@bb www.bb ');
  assert.equal(own('of a bb '), 'of the central bank ', 'the longest');
  assert.equal(own('বিবি। বিবি '), 'বাংলাদেশ ব্যাংক। বাংলাদেশ ব্যাংক ');
  assert.equal(own('up -> down '), 'up → down ');
  // Enter comes next.
  assert.deepEqual(corrections('by bb\n', { ...ALL, replacements }), [{ start: 3, end: 5, put: 'Bangladesh Bank' }]);
});

test('the box holds one replacement on each line', () => {
  const { replacements } = replacementsFrom(' bb = Bangladesh Bank \n\nf=a = b\n');
  assert.deepEqual(replacements, [
    { typed: 'bb', put: 'Bangladesh Bank' },
    { typed: 'f', put: 'a = b' },
  ]);
  assert.equal(replacementLines(replacements), 'bb = Bangladesh Bank\nf = a = b');
  assert.deepEqual(replacementsFrom('a = b\nbb Bangladesh'), { bad: 'bb Bangladesh' });
  assert.deepEqual(replacementsFrom('a ='), { bad: 'a =' });
  assert.deepEqual(replacementsFrom(''), { replacements: [] });
});
