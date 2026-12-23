import test from 'node:test';
import assert from 'node:assert/strict';
import { caseUnits, hasText, moveSpaces, nextCase, previewOf, renameCommands, wordAt } from '../../src/quickmodel.js';

const cased = (text, how) => caseUnits(text, how).join('');

test('case is changed as in Word', () => {
  assert.equal(cased('the BANK’s rate', 'upper'), 'THE BANK’S RATE');
  assert.equal(cased('The BANK', 'lower'), 'the bank');
  assert.equal(cased("don't STOP at 3rd base (now)", 'title'), "Don't Stop At 3rd Base (Now)");
  assert.equal(cased('DEPOSITS ROSE 3.5 PERCENT. LOANS FELL! WHY? i THINK I KNOW', 'sentence'), 'Deposits rose 3.5 percent. Loans fell! Why? i think I know'.replace('i think', 'I think'));
  // Letters without capitals stay; one string for each UTF-16 unit.
  assert.equal(cased('তারল্য ok', 'upper'), 'তারল্য OK');
  for (const text of ['straße 😀 x', 'İstanbul']) assert.equal(caseUnits(text, 'upper').length, text.length);
  assert.equal(cased('straße', 'upper'), 'STRASSE');
});

test('Shift+F3 goes round', () => {
  assert.equal(nextCase('net profit'), 'title');
  assert.equal(nextCase('Net Profit'), 'upper');
  assert.equal(nextCase('NET PROFIT'), 'lower');
  assert.equal(nextCase('profit rose. loans fell.'), 'sentence');
  assert.equal(nextCase('Profit rose. Loans fell.'), 'upper');
  assert.equal(nextCase('তারল্য 12'), null);
});

test('the word at the cursor', () => {
  assert.deepEqual(wordAt("we don't know", 5), { from: 3, to: 8 });
  assert.deepEqual(wordAt('ab cd', 2), { from: 0, to: 2 });
  assert.deepEqual(wordAt('a  b', 2), { from: 2, to: 2 });
});

test('words that are moved keep one space round them', () => {
  const at = (before, after, left, right, text = 'quick') => moveSpaces(text, { before, after }, { left, right });
  // "the quick fox jumps": from between two spaces, to after "fox".
  assert.deepEqual(at(' ', ' ', 'x', ' '), { takeBefore: false, takeAfter: true, lead: ' ', trail: '' });
  assert.deepEqual(at(' ', '.', ' ', 'j'), { takeBefore: true, takeAfter: false, lead: '', trail: ' ' });
  assert.deepEqual(at('', ' ', '.', ''), { takeBefore: false, takeAfter: true, lead: ' ', trail: '' });
  // The whole line; the middle of a word; part of a word; with its space.
  assert.deepEqual(at('', '', '', ''), { takeBefore: false, takeAfter: false, lead: '', trail: '' });
  assert.equal(at(' ', ' ', 'a', 'b').lead, '');
  assert.deepEqual(at('n', ' ', 'x', ' '), { takeBefore: false, takeAfter: false, lead: '', trail: '' });
  assert.equal(at(' ', 'f', 'x', ' ', 'quick ').lead, '');
});

const text = (name, words) => ({ name, blocks: [{ id: 'x', content: { type: 'paragraph', inlines: [{ type: 'text', text: words }] } }] });

test('saved texts are shown by their first words', () => {
  assert.equal(previewOf(text('A', 'Unaudited  figures.').blocks), 'Unaudited figures.');
  const list = { content: { type: 'list', items: [{ inlines: [{ type: 'text', text: 'one' }], children: [{ inlines: [{ type: 'data_pill', reference: 'T[A]' }] }] }] } };
  assert.equal(previewOf([list, ...text('A', 'x'.repeat(80)).blocks], 10), 'one … xxxx…');
});

test('saved texts are renamed and dropped where they are', () => {
  const texts = [text('One', '1'), text('Two', '2'), text('Three', '3')];
  assert.equal(hasText(texts, 'TWO'), true);
  assert.deepEqual(renameCommands(texts, ['One', 'Two', 'Three']).commands, []);
  assert.deepEqual(renameCommands(texts, ['One', 'two', 'TWO']), { twice: 'TWO' });
  const { commands } = renameCommands(texts, ['', 'Three', 'Two']);
  assert.deepEqual(
    commands.map((c) => [c.op, c.name || c.text.name, c.index]),
    [
      ['remove_saved_text', 'One', undefined],
      ['remove_saved_text', 'Two', undefined],
      ['remove_saved_text', 'Three', undefined],
      ['save_text', 'Three', 0],
      ['save_text', 'Two', 1],
    ],
  );
  assert.equal('was' in commands[3].text, false);
});
