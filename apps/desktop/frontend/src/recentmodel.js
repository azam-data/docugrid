// How the recent reports read in the list and the menu. No DOM.

const DAY_MS = 24 * 60 * 60 * 1000;

function midnight(date) {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
}

/** When a report was last opened or saved, in the PC's own time: "Today,
 * 14:05", "Yesterday, 09:10", else the date. `at` and `now` are
 * milliseconds since 1970. */
export function whenLabel(at, now) {
  const date = new Date(at);
  const time = `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`;
  // Rounded, since a day the clocks change is an hour longer or shorter.
  const days = Math.round((midnight(new Date(now)) - midnight(date)) / DAY_MS);
  if (days === 0) return `Today, ${time}`;
  if (days === 1) return `Yesterday, ${time}`;
  return date.toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' });
}
