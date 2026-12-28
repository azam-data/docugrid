// The search for commands (Phase 13): which ones a few typed words mean,
// best first. Pure functions, so they can be tested without a page.

/** As compared: small letters, and Word's American spelling for ours. */
const plain = (text) => text.toLowerCase().normalize('NFC').replaceAll('colour', 'color').replaceAll('centre', 'center').replaceAll('’', "'");

const wordsOf = (text) => plain(text).split(/[^\p{L}\p{M}\p{N}+%$&']+/u).filter(Boolean);

/** The keyboard shortcut that a button's tip names first, or ''. */
export function shortcutIn(tip) {
  const found = /\(((?:(?:Ctrl|Alt|Shift)\+)+(?:Enter|Up|Down|Tab|F\d+|\S)|F\d+|Delete)(?![A-Za-z])/.exec(tip || '');
  return found ? found[1] : '';
}

/** How well one typed word fits a command, 0 the best; -1 for not at all. */
function wordRank(word, { label, also, where, tip }) {
  const starts = (text) => wordsOf(text).some((w) => w.startsWith(word));
  if (starts(label)) return 0;
  if (starts(also || '')) return 1;
  if (plain(label).includes(word)) return 2;
  if (starts(where || '')) return 4;
  return starts(tip || '') ? 6 : -1;
}

/** The commands (`{ label, also, where, tip, panel, why }`) that hold every
 * word of `typed`, best first, at most `most`. Those of the panel on show
 * (`panel`; a command without one is of every panel) come before others that
 * fit as well, one that can't be used now (`why`) gives way to one that
 * nearly fits, and the same command on two tabs is listed once. */
export function findCommands(commands, typed, panel, most = 12) {
  const words = wordsOf(typed);
  if (!words.length) return [];
  const whole = words.join(' ');
  const ranked = [];
  for (const command of commands) {
    const ranks = words.map((w) => wordRank(w, command));
    if (ranks.includes(-1)) continue;
    const label = wordsOf(command.label).join(' ');
    const first = label === whole ? -3 : label.startsWith(whole) ? -1 : 0;
    const elsewhere = command.panel && command.panel !== panel ? 0.5 : 0;
    ranked.push({ command, rank: Math.max(...ranks) * 2 + first + elsewhere + (command.why ? 6 : 0) });
  }
  // The sort keeps the ribbon's own order among equals.
  ranked.sort((a, b) => a.rank - b.rank);
  const seen = new Set();
  const out = [];
  for (const { command } of ranked) {
    const key = `${command.label}\n${command.tip}`;
    if (!seen.has(key)) out.push(command);
    seen.add(key);
  }
  return out.slice(0, most);
}
