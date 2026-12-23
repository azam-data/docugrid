// The working out behind quicker editing (Phase 11 part 6): changing case,
// the spaces round moved words, and what "Saved texts" sends to the app
// core. Plain values in and out, unit tested.

const LETTER = /[\p{L}\p{M}]/u;
/** What a word is made of; the apostrophe keeps "don't" one word. */
const IN_WORD = /[\p{L}\p{M}\p{N}'’]/u;
/** The end of a sentence, in English, Bangla and Arabic. */
const STOP = /[.!?।؟]/u;

// ---------------------------------------------------------------- case

/** The ways to change case: [how, menu label]. */
export const CASES = [
  ['sentence', 'Sentence case.'],
  ['lower', 'lowercase'],
  ['upper', 'UPPERCASE'],
  ['title', 'Capitalize Each Word'],
];

/** A capital, where the letter has one that is one letter (not ß). */
function capital(c) {
  const up = c.toUpperCase();
  return [...up].length === 1 ? up : c;
}

/** `text` in the case `how`, as one string for each UTF-16 unit of it (the
 * second half of a letter of two units is empty), so that pieces with
 * different formatting can be changed apart. */
export function caseUnits(text, how) {
  const out = [];
  const letters = [...text];
  /** Where a capital goes next: in 'title' at each word's start, in
   * 'sentence' at each sentence's. */
  let start = true;
  let stopped = false;
  letters.forEach((c, i) => {
    let put = c;
    if (how === 'upper') put = c.toUpperCase();
    else {
      put = c.toLowerCase();
      const alone = c === 'I' && !IN_WORD.test(letters[i - 1] ?? ' ') && !/[\p{L}\p{M}\p{N}]/u.test(letters[i + 1] ?? ' ');
      if (LETTER.test(c) && how !== 'lower' && (start || (how === 'sentence' && alone))) put = capital(c);
    }
    if (how === 'title') start = !IN_WORD.test(c);
    else if (/\s/.test(c)) start = start || stopped;
    else if (STOP.test(c)) stopped = true;
    else if (IN_WORD.test(c)) start = stopped = false;
    out.push(put, ...Array(c.length - 1).fill(''));
  });
  return out;
}

/** The case that Shift+F3 gives `text` next, as Word does: small letters,
 * then capitals at the start of words (of the sentence, when it is one),
 * then all capitals. Null when it has no letters with capitals. */
export function nextCase(text) {
  const lower = text.toLowerCase();
  const upper = text.toUpperCase();
  if (lower === upper) return null;
  if (text === upper) return 'lower';
  if (text !== lower) return 'upper';
  return /[.!?](\s|$)/.test(text) ? 'sentence' : 'title';
}

/** The word round offset `at` of `text`, `{ from, to }`; empty when there
 * is none. */
export function wordAt(text, at) {
  let from = at;
  let to = at;
  while (from > 0 && IN_WORD.test(text[from - 1])) from -= 1;
  while (to < text.length && IN_WORD.test(text[to])) to += 1;
  return { from, to };
}

// ---------------------------------------------------------------- moving text

const isWord = (c) => c !== '' && IN_WORD.test(c);

/** The spaces to see to when whole words (`text`) are dragged from between
 * `before` and `after` to between `left` and `right` (one letter each, ''
 * at an end): `takeBefore`, `takeAfter`: the space on that side goes with
 * them; `lead`, `trail`: a space to put in beside them. */
export function moveSpaces(text, { before, after }, { left, right }) {
  const none = { takeBefore: false, takeAfter: false, lead: '', trail: '' };
  // Not words, or part of a word.
  if (!isWord(text[0] ?? '') || !isWord(text[text.length - 1]) || isWord(before) || isWord(after)) return none;
  // Into the middle of a word: just as dropped.
  const inside = isWord(left) && isWord(right);
  const takeAfter = after === ' ' && (before === ' ' || before === '');
  return {
    takeBefore: !takeAfter && before === ' ',
    takeAfter,
    lead: !inside && (isWord(left) || /[.,;:!?)\]%”।]/.test(left)) ? ' ' : '',
    trail: !inside && (isWord(right) || /[([“]/.test(right)) ? ' ' : '',
  };
}

// ---------------------------------------------------------------- saved texts

const sameName = (a, b) => a.toLowerCase() === b.toLowerCase();

/** The first words of a saved text, to show what it is. */
export function previewOf(blocks, most = 60) {
  const words = [];
  const inlines = (list) => words.push((list || []).map((i) => i.text ?? (i.type === 'line_break' ? ' ' : '…')).join(''));
  const items = (list) =>
    list.forEach((it) => {
      inlines(it.inlines);
      items(it.children || []);
    });
  for (const { content: c } of blocks) {
    if (c.type === 'list') items(c.items);
    else if (c.type === 'equation') words.push(c.latex);
    else inlines(c.inlines);
  }
  const text = words.join(' ').replace(/\s+/g, ' ').trim();
  return text.length > most ? `${text.slice(0, most).trimEnd()}…` : text;
}

/** Whether `texts` has one called `name`. */
export const hasText = (texts, name) => texts.some((t) => sameName(t.name, name));

/** The commands that give `texts` the new `names` (in the same order; an
 * empty one drops its text), or `{ twice }`: a name used twice. */
export function renameCommands(texts, names) {
  const kept = names.filter(Boolean);
  const twice = kept.find((n, i) => kept.slice(0, i).some((m) => sameName(n, m)));
  if (twice) return { twice };
  const changed = texts.filter((t, i) => names[i] !== t.name);
  const commands = changed.map(({ name }) => ({ op: 'remove_saved_text', name }));
  // The renamed ones go back in their places, first to last.
  texts
    .map((t, i) => ({ ...t, name: names[i], was: t.name }))
    .filter((t) => t.name)
    .forEach(({ was, ...text }, index) => {
      if (text.name !== was) commands.push({ op: 'save_text', text, index });
    });
  return { commands };
}
