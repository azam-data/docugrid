// How a list's items are marked (Phase 12), apart from the page so that it
// can be unit tested: the same rules as `list.rs` in crates/docugrid-ast
// (change both). A look is `{ markers, start, continues }`, null for a list
// that looks as lists always did. A marker is written as the first item's:
// `1.`, `a)`, `(i)`, `1.1`, or the bullet itself.

export const MAX_LEVELS = 8;
export const MAX_START = 9999;

/** The numbers and bullets offered, each with what the first items show. */
export const NUMBERS = [['1.', '1.  2.  3.'], ['1)', '1)  2)  3)'], ['a)', 'a)  b)  c)'], ['a.', 'a.  b.  c.'], ['i.', 'i.  ii.  iii.'], ['1.1', '1  1.1  1.1.1']];
export const BULLETS = [['•', 'Dots  •'], ['–', 'Dashes  –'], ['▪', 'Squares  ▪'], ['✓', 'Ticks  ✓']];

const NUMBER = /^(?:([1aAiI])[.)]|\(([1aAiI])\))$/;
// A sign that shows by itself: no letter, number, space or joining sign.
const BULLET = /^[^\p{L}\p{N}\p{M}\p{C}\p{Z}]$/u;

/** Whether a marker numbers the items. */
export const isNumber = (marker) => marker === '1.1' || NUMBER.test(marker);
export const isMarker = (marker) => typeof marker === 'string' && (isNumber(marker) || BULLET.test(marker));

const usual = (ordered, level) => (ordered ? '1.' : ['•', '‣', '–'][level % 3]);

/** What the items at `level` (0: the list's own) have before them. */
export function markerAt(look, ordered, level) {
  const markers = look?.markers ?? [];
  return markers[level] ?? (markers[markers.length - 1] === '1.1' ? '1.1' : usual(ordered, level));
}

/** `look` as the app core would keep it: only what differs from an
 * automatic list; null when nothing does. */
export function cleanLook(look, ordered) {
  const out = {};
  const given = Array.isArray(look?.markers) ? look.markers.slice(0, MAX_LEVELS) : [];
  if (given.every(isMarker) && given.length && isNumber(given[0]) === ordered) {
    const markers = [...given];
    while (markers.length && markers[markers.length - 1] === markerAt({ markers: markers.slice(0, -1) }, ordered, markers.length - 1)) markers.pop();
    if (markers.length) out.markers = markers;
  }
  if (ordered && look?.continues === true) out.continues = true;
  else if (ordered && Number.isInteger(look?.start) && look.start > 1 && look.start <= MAX_START) out.start = look.start;
  return Object.keys(out).length ? out : null;
}

/** The same from the JSON a copied list has with it. */
export function readLook(json, ordered) {
  try {
    return cleanLook(JSON.parse(json), ordered);
  } catch {
    return null;
  }
}

/** A list's `{ ordered, look }` with `marker` before the items at `level`. */
export function withMarker({ ordered, look }, level, marker) {
  const now = level ? ordered : isNumber(marker);
  // A list that turns from numbers to bullets keeps nothing of its levels.
  const markers = now === ordered ? [...(look?.markers ?? [])] : [];
  for (let i = markers.length; i < level; i += 1) markers.push(markerAt(look, now, i));
  markers[level] = marker;
  // These numbers go on through all the levels below.
  if (marker === '1.1') markers.length = level + 1;
  return { ordered: now, look: cleanLook({ ...look, markers }, now) };
}

/** The number `n` as `kind` (the first one) counts. */
function counted(kind, n) {
  if (kind === '1') return String(n);
  let out = '';
  if (/a/i.test(kind)) {
    for (let left = n; left > 0; left = Math.floor((left - 1) / 26)) out = String.fromCharCode(97 + ((left - 1) % 26)) + out;
  } else {
    const parts = [[1000, 'm'], [900, 'cm'], [500, 'd'], [400, 'cd'], [100, 'c'], [90, 'xc'], [50, 'l'], [40, 'xl'], [10, 'x'], [9, 'ix'], [5, 'v'], [4, 'iv'], [1, 'i']];
    let left = n;
    for (const [value, letters] of parts) for (; left >= value; left -= value) out += letters;
  }
  return kind === kind.toUpperCase() ? out.toUpperCase() : out;
}

/** What stands before an item: `numbers` are those of the numbered levels
 * down to it. */
export function markerText(marker, numbers) {
  if (marker === '1.1') return numbers.join('.');
  const kind = NUMBER.exec(marker);
  return kind ? marker.replace(/[1aAiI]/, counted(kind[1] ?? kind[2], numbers[numbers.length - 1])) : marker;
}
