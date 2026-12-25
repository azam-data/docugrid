// The symbols of Insert > Symbol (Phase WP) and the ones used last. No DOM.

/** The symbols, as `[group, [[symbol, name], ...]]`. A test in
 * docugrid-typeset checks that the bundled fonts have every one. */
export const SYMBOLS = [
  [
    'Currency',
    [
      ['৳', 'Taka'],
      ['$', 'Dollar'],
      ['€', 'Euro'],
      ['£', 'Pound'],
      ['¥', 'Yen or yuan'],
      ['₹', 'Indian rupee'],
      ['₨', 'Rupee'],
      ['₺', 'Turkish lira'],
      ['¢', 'Cent'],
    ],
  ],
  [
    'Marks',
    [
      ['©', 'Copyright'],
      ['®', 'Registered'],
      ['™', 'Trade mark'],
      ['§', 'Section'],
      ['¶', 'Paragraph'],
      ['†', 'Dagger'],
      ['‡', 'Double dagger'],
      ['•', 'Bullet'],
      ['№', 'Number'],
      ['°', 'Degree'],
      ['‰', 'Per thousand'],
      ['…', 'Ellipsis'],
    ],
  ],
  [
    'Dashes and quotes',
    [
      ['–', 'En dash'],
      ['—', 'Em dash'],
      ['‘', 'Opening single quote'],
      ['’', 'Closing single quote'],
      ['“', 'Opening double quote'],
      ['”', 'Closing double quote'],
      ['«', 'Opening angle quote'],
      ['»', 'Closing angle quote'],
    ],
  ],
  [
    'Maths',
    [
      ['±', 'Plus or minus'],
      ['×', 'Times'],
      ['÷', 'Divided by'],
      ['−', 'Minus'],
      ['≈', 'About'],
      ['≠', 'Not equal'],
      ['≤', 'At most'],
      ['≥', 'At least'],
      ['∞', 'Infinity'],
      ['∑', 'Sum'],
      ['√', 'Root'],
      ['Δ', 'Delta'],
      ['µ', 'Micro'],
      ['π', 'Pi'],
      ['σ', 'Sigma'],
      ['½', 'Half'],
      ['¼', 'Quarter'],
      ['¾', 'Three quarters'],
    ],
  ],
  [
    'Arrows',
    [
      ['←', 'Left'],
      ['→', 'Right'],
      ['↑', 'Up'],
      ['↓', 'Down'],
      ['↔', 'Both ways'],
      ['⇒', 'Leads to'],
    ],
  ],
  ['Bangla digits', [...'০১২৩৪৫৬৭৮৯'].map((d, n) => [d, `Bangla ${n}`])],
  ['Arabic digits', [...'٠١٢٣٤٥٦٧٨٩'].map((d, n) => [d, `Arabic ${n}`])],
];

/** What can't be seen, as `[character, words, what it does]`. */
export const UNSEEN = [
  ['\u00A0', 'No-break space', 'Keeps the words on both sides on one line, as in Tk 500'],
  ['\u2011', 'No-break hyphen', 'A hyphen where the line never breaks'],
  ['\u00AD', 'Soft hyphen', 'Where a long word may break; shown only when it does'],
  ['\u202F', 'Narrow no-break space', 'Half as wide, as before a unit'],
  ['\u2003', 'Em space', 'As wide as the letters are tall'],
  ['\u200C', 'Non-joiner', 'Keeps two Bangla or Arabic letters from joining'],
  ['\u200D', 'Joiner', 'Joins two Bangla or Arabic letters'],
];

const NAMES = new Map([...SYMBOLS.flatMap(([, list]) => list), ...UNSEEN]);
const MAX_RECENT = 16;

/** A symbol's name. */
export const symbolName = (symbol) => NAMES.get(symbol);

/** What a symbol's button shows: itself, or words where there is nothing
 * to see. */
export const symbolFace = (symbol) => (UNSEEN.some(([c]) => c === symbol) ? NAMES.get(symbol) : symbol);

/** The symbols used last, `symbol` now the first. */
export function withRecent(recent, symbol) {
  return [symbol, ...recent.filter((s) => s !== symbol && NAMES.has(s))].slice(0, MAX_RECENT);
}
