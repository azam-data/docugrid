// The index (Phase 11 part 8): working out, kept apart from the screen so it
// can be unit tested. The app core sorts the terms and the layout finds
// their pages.

/** Most letters of a term (`IndexTerm::MAX_CHARS`). */
export const MAX_TERM = 100;

export const isTerm = (t) => typeof t === 'string' && t.trim() !== '' && [...t].length <= MAX_TERM && !/\p{Cc}/u.test(t);

/** "Liquidity", or "Liquidity > coverage ratio". */
export const termLabel = ({ term, sub }) => (sub ? `${term} > ${sub}` : term);

const tidy = (t) => (t || '').replace(/\s+/g, ' ').trim();

/** The form's values as a term, `{ attrs }` or `{ error }`. */
export function termFromForm(values) {
  const term = tidy(values.term);
  const sub = tidy(values.sub) || null;
  if (!term) return { error: 'Type what the index should say.' };
  if (!isTerm(term) || (sub && !isTerm(sub))) return { error: `A term has at most ${MAX_TERM} letters.` };
  return { attrs: { term, sub } };
}

/** The index in the classic editor, one line a term: `{ text, sub }`.
 * `terms` are the app core's (`index_terms`). */
export function indexLines(terms) {
  const line = (t, sub) => ({ text: t.places ? `${t.term} (${t.places} ${t.places === 1 ? 'place' : 'places'})` : t.term, sub });
  return terms.flatMap((t) => [line(t, false), ...t.subs.map((s) => line(s, true))]);
}
