// Find and replace, and the status bar's counts (Phase 11): the parts that
// need no page, tested by themselves (tests/unit/findmodel.test.mjs).

const num = (n) => n.toLocaleString('en');
const some = (n, one, many) => `${num(n)} ${n === 1 ? one : many}`;

/** The first match at or after editor position `from`, else the first one
 * (the search goes round); -1 when there is none. `spots` are the matches'
 * editor positions, null for one that is gone. */
export function firstFrom(spots, from) {
  const i = spots.findIndex((s) => s && s.from >= from);
  return i >= 0 ? i : spots.length ? 0 : -1;
}

/** One step on from match `i` of `count`, going round at either end. */
export function stepFrom(i, count, back) {
  if (!count) return -1;
  if (i < 0) return back ? count - 1 : 0;
  return (i + (back ? count - 1 : 1)) % count;
}

const sameText = (a, b) => a.block === b.block && a.footnote === b.footnote && JSON.stringify(a.slot) === JSON.stringify(b.slot);

/** Where to go on after match `i` (at `old`) became `with`: past any match
 * in the new text itself, so replacing "a" with "aa" ends. */
export function afterReplace(places, i, old, withText) {
  let next = i;
  const end = old.start + withText.length;
  while (next < places.length && sameText(places[next], old) && places[next].start < end) next += 1;
  return places.length ? next % places.length : -1;
}

/** "3 of 17", "No matches", or how many when none is picked. */
export function foundLabel(i, total) {
  if (!total) return 'No matches';
  return i >= 0 ? `${num(i + 1)} of ${num(total)}` : some(total, 'match', 'matches');
}

/** What a search left alone, in words; '' when nothing. */
export function leftNote(left) {
  const parts = [
    [left.live_values, 'live value', 'live values'],
    [left.table_cells, 'table cell', 'table cells'],
    [left.equations, 'equation', 'equations'],
    [left.titles, 'title, header or footer', 'titles, headers or footers'],
  ]
    .filter(([n]) => n > 0)
    .map(([n, one, many]) => some(n, one, many));
  if (!parts.length) return '';
  const last = parts.pop();
  const list = parts.length ? `${parts.join(', ')} and ${last}` : last;
  return `Also in ${list}, which Replace leaves alone.`;
}

/** The status bar's words: `{ pages, words, characters }`. `all` and the
 * selection's `part` are `count_words` answers, or null. */
export function countLabels(pages, all, part) {
  const of = (key, one, many) => {
    if (!all) return '';
    return part ? `${num(part[key])} of ${some(all[key], one, many)}` : some(all[key], one, many);
  };
  return {
    pages: pages ? some(pages, 'page', 'pages') : '',
    words: of('words', 'word', 'words'),
    characters: of('characters', 'character', 'characters'),
  };
}
