// Comments (Phase TC): what the margin works out without a page. Pure
// functions, unit tested.

const two = (n) => String(n).padStart(2, '0');

/** `now` as a comment keeps it: the PC's own time, with its zone. */
export function stamp(now) {
  const off = -now.getTimezoneOffset();
  const zone = `${off < 0 ? '-' : '+'}${two(Math.floor(Math.abs(off) / 60))}:${two(Math.abs(off) % 60)}`;
  const day = `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
  return `${day}T${two(now.getHours())}:${two(now.getMinutes())}:${two(now.getSeconds())}${zone}`;
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** When something was said, for its card: "21:05" today, "26 Dec, 21:05"
 * this year, else with the year; '' when it is no time. */
export function said(created, now) {
  const at = new Date(created);
  if (Number.isNaN(at.getTime())) return '';
  const time = `${two(at.getHours())}:${two(at.getMinutes())}`;
  if (at.toDateString() === now.toDateString()) return time;
  const day = `${at.getDate()} ${MONTHS[at.getMonth()]}`;
  return at.getFullYear() === now.getFullYear() ? `${day}, ${time}` : `${day} ${at.getFullYear()}, ${time}`;
}

/** `comments` in the order of the text; `at` gives where each one is by its
 * id (a number, more is later). Two at one place stay as they were made. */
export function inTextOrder(comments, at) {
  const place = (c) => at.get(c.id) ?? Infinity;
  return comments
    .map((c, i) => [c, i])
    .sort(([a, i], [b, j]) => (place(a) === place(b) ? i - j : place(a) < place(b) ? -1 : 1))
    .map(([c]) => c);
}

/**
 * Where the cards go down the margin so that none covers another. `wanted`
 * is the height of each one's words in the text (null: not known, right
 * after the card before), `heights` each card's own, and `now` the card that
 * must stand beside its words (-1: none), with the others making room.
 */
export function placeCards(wanted, heights, gap, now = -1) {
  const top = [];
  const after = (i) => (i ? top[i - 1] + heights[i - 1] + gap : 0);
  const down = (from) => {
    for (let i = from; i < wanted.length; i += 1) top[i] = Math.max(after(i), wanted[i] ?? 0);
  };
  down(0);
  if (now < 0 || now >= wanted.length || wanted[now] === null) return top;
  top[now] = Math.max(0, wanted[now]);
  for (let i = now - 1; i >= 0; i -= 1) top[i] = Math.min(top[i], top[i + 1] - gap - heights[i]);
  // No room above: they start at the top and push the rest down.
  if (top[0] < 0) {
    top[0] = 0;
    for (let i = 1; i <= now; i += 1) top[i] = Math.max(top[i], after(i));
  }
  down(now + 1);
  return top;
}

/** The comment at a point of a page: of the marks (`{ mark, at }`) over it,
 * the smallest one's, as its index; -1 for none. */
export function markAt(marks, { page, x, y }) {
  const size = ({ at }) => (at.right - at.left) * (at.bottom - at.top);
  const over = marks.filter(({ at }) => at.page === page && x >= at.left && x <= at.right && y >= at.top && y <= at.bottom);
  over.sort((a, b) => size(a) - size(b));
  return over.length ? over[0].mark : -1;
}
