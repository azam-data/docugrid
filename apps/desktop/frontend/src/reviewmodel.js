// The review pane (Phase TC): what it works out without a page. Pure
// functions, unit tested.

/** Most cards drawn at a time, round the one in use. */
const MAX_CARDS = 200;

const DONE = { inserted: 'Added', deleted: 'Deleted', formatted: 'Formatted' };

/** What a change (one of `changes`) is, for its card: `{ what, text }`,
 * such as "Formatted: bold" and the words. */
export function describe({ kind, text, looks }) {
  const what = DONE[kind];
  if (looks?.length) return { what: `${what}: ${looks.join(', ')}`, text };
  if (/^¶+$/.test(text)) return { what: `${what} a paragraph break`, text: '' };
  return { what, text: text.replace(/¶(?=.)/gs, ' ¶ ') };
}

/** The tracked changes and the open comments as one list in the order of
 * the text: `{ id, change }` or `{ id, comment }`, each with `from`. `spot`
 * gives where one starts (a number, or null when it is not in the text). */
export function reviewItems(changes, comments, spotOfChange, spotOfComment) {
  const items = [
    ...changes.map((change, i) => ({ id: change.id, change, from: spotOfChange(i) })),
    ...comments.filter((c) => !c.resolved).map((comment) => ({ id: `comment:${comment.id}`, comment, from: spotOfComment(comment) })),
  ];
  let last = 0;
  // A change without a spot stays after the one before it: they come in order.
  for (const item of items) {
    if (item.change) last = item.from ?? last;
    item.from ??= item.change ? last : Infinity;
  }
  return items.sort((a, b) => (a.from === b.from ? 0 : a.from - b.from));
}

/** The item to go to from `current` (its place in the list, -1 for none):
 * the next one or the one before (`back`), round the ends; with none in use
 * the one at or after `caret`. -1 for an empty list. */
export function step(items, current, back, caret) {
  const n = items.length;
  if (!n) return -1;
  if (current >= 0) return (current + (back ? n - 1 : 1)) % n;
  const at = items.findIndex((i) => i.from >= caret);
  if (back) return (at < 0 ? n : at) === 0 ? n - 1 : (at < 0 ? n : at) - 1;
  return Math.max(at, 0);
}

/** Which of `n` cards to draw: `[from, to)`, with `current` among them. */
export function drawn(n, current) {
  const from = Math.max(0, Math.min(current - MAX_CARDS / 2, n - MAX_CARDS));
  return [from, Math.min(n, from + MAX_CARDS)];
}

const some = (n, one) => `${n.toLocaleString('en')} ${one}${n === 1 ? '' : 's'}`;

/** How much there is to go through: "3 changes, 1 comment". */
export function reviewCount(changes, comments) {
  return [changes && some(changes, 'change'), comments && some(comments, 'comment')].filter(Boolean).join(', ');
}

export const settledSaid = (count, accept) => `${accept ? 'Accepted' : 'Rejected'} ${some(count, 'change')}. ${count === 1 ? 'Undo brings it back.' : 'One Undo brings them all back.'}`;
