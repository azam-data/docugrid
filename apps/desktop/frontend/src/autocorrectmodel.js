// AutoCorrect (Phase 11 part 5): what to change once a key is typed, worked
// out on plain text and tested by itself
// (tests/unit/autocorrectmodel.test.mjs).

/** Most letters before the cursor that a change can depend on: the longest
 * text a replacement stands for, and room to see the script. */
export const LOOK_BACK = 200;

/** Ends a word: a space, a closing mark, a stop in any of the scripts. */
const ENDS_WORD = /[\s.,;:!?)\]}"'”’»…।॥،؛؟]/;
/** What may stand before a word or an opening quote. A place such as a live
 * value or a footnote is U+FFFC, and closes. */
const OPENS = /[\s([{<«\-–—]/;
/** Curly quotes as `[opening, closing]`; Arabic has them the other way
 * round, as they don't turn over in right-to-left text. */
const QUOTES = { '"': ['“', '”'], "'": ['‘', '’'] };
/** The quote that another kind may directly follow and still open. */
const OUTER = { '"': "'", "'": '"' };

const ARABIC = /[\u0600-\u06ff\u0750-\u077f\u08a0-\u08ff\ufb50-\ufdff\ufe70-\ufefc]/;

/** Whether the text goes by Arabic's quotes: its last letter's script, or
 * `arabic` (the paragraph's setting) where there is no letter yet. */
function isArabic(text, arabic) {
  const last = text.match(/\p{L}(?=\P{L}*$)/u);
  return last ? ARABIC.test(last[0]) : arabic;
}

function curly(before, quote, arabic) {
  const pair = (q) => (isArabic(before, arabic) ? [...QUOTES[q]].reverse() : QUOTES[q]);
  const prev = before.at(-1);
  const opens = prev === undefined || OPENS.test(prev) || (prev === pair(OUTER[quote])[0] && !isClosing(before, prev));
  return pair(quote)[opens ? 0 : 1];
}

/** Whether the quote ending `before` closes: something is quoted before it. */
const isClosing = (before, quote) => {
  const prev = before.slice(0, -quote.length).at(-1);
  return prev !== undefined && !OPENS.test(prev);
};

/** The user's own replacement for the word that ends `text`, as
 * `[start, put]`, or null; the longest that fits. One in small letters is
 * also made for the word with a capital, and then starts with one. */
function ownReplacement(text, replacements) {
  let best = null;
  for (const { typed, put } of replacements) {
    const start = text.length - typed.length;
    if (start < 0 || (best && start >= best[0])) continue;
    const prev = text[start - 1];
    if (prev !== undefined && !OPENS.test(prev) && !/[“”‘’"'\ufffc]/.test(prev)) continue;
    const found = text.slice(start);
    if (found === typed) best = [start, put];
    else if (typed === typed.toLowerCase() && found === capital(typed)) best = [start, capital(put)];
  }
  return best;
}

function capital(text) {
  const [first = ''] = text;
  return first.toUpperCase() + text.slice(first.length);
}

/** The dash for typed hyphens, as Word makes it: a space after ` -` or ` --`
 * gives an en dash; a letter right after `word--` an em dash, a digit
 * between two numbers an en dash. */
function dash(text, last) {
  const spaced = last === ' ' && text.match(/\S (--?)$/);
  if (spaced) return [text.length - spaced[1].length, '–'];
  const joined = /[\p{L}\p{N}]/u.test(last) && text.match(/([\p{L}\p{M}\p{N}”’)\]])--$/u);
  if (!joined) return null;
  return [text.length - 2, /\p{N}/u.test(last) && /\p{N}/u.test(joined[1]) ? '–' : '—'];
}

/** What to change now that the last letter of `text` (the paragraph up to
 * the cursor, or its last `LOOK_BACK` letters) was typed: a list of
 * `{ start, end, put }` places in `text`, in order. `text` ending in
 * '\n' means Enter comes next. `settings` are the user's; `arabic`: the
 * paragraph is set to Arabic. */
export function corrections(text, { quotes, dashes, replacements }, arabic = false) {
  const last = [...text.slice(-2)].at(-1);
  if (!last) return [];
  const end = text.length - last.length;
  const before = text.slice(0, end);
  const changes = [];
  const own = ENDS_WORD.test(last) && ownReplacement(before, replacements);
  const hyphens = !own && dashes && dash(before, last);
  const change = own || hyphens;
  if (change) changes.push({ start: change[0], end, put: change[1] });
  if (quotes && QUOTES[last]) changes.push({ start: end, end: text.length, put: curly(before, last, arabic) });
  return changes;
}

/** The replacements as the box shows them, one on each line. */
export const replacementLines = (replacements) => replacements.map(({ typed, put }) => `${typed} = ${put}`).join('\n');

/** The replacements in the box: `{ replacements }`, or `{ bad }`, the first
 * line that isn't one. The first `=` parts them, so the text put in may
 * hold more of them. */
export function replacementsFrom(text) {
  const replacements = [];
  for (const line of text.split('\n').filter((l) => l.trim())) {
    const [, typed, put] = line.match(/^\s*([^=]*?)\s*=\s*(.*?)\s*$/) || [];
    if (!typed || !put) return { bad: line.trim() };
    replacements.push({ typed, put });
  }
  return { replacements };
}
