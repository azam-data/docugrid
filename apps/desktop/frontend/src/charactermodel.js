// The look of characters beyond bold and colour (Phase WP): letter spacing
// as the app core keeps it (`Marks` in crates/docugrid-ast), in tenths of a
// point. No DOM.

export const MIN_SPACING = -50;
export const MAX_SPACING = 200;

/** Letter spacings to pick from, as `[tenths of a point, words]`. */
export const LETTER_SPACINGS = [
  [0, 'Normal letter spacing'],
  [-5, 'Closer: 0.5 pt'],
  [5, 'Wider: 0.5 pt'],
  [10, 'Wider: 1 pt'],
  [20, 'Wider: 2 pt'],
];

/** Whether `v` is a letter spacing that the app core keeps. */
export const isSpacing = (v) => Number.isInteger(Number(v)) && Number(v) !== 0 && Number(v) >= MIN_SPACING && Number(v) <= MAX_SPACING;

/** A letter spacing in points (as typed) in tenths; null for none and
 * undefined for one that can't be kept. */
export function spacingFrom(points) {
  const tenths = Math.round(Number(points) * 10);
  if (tenths === 0) return null;
  return isSpacing(tenths) ? tenths : undefined;
}

/** A CSS `letter-spacing` in tenths of a point, or null. */
export function cssSpacing(value) {
  const m = /^(-?[\d.]+)(pt|px)$/.exec(String(value).trim().toLowerCase());
  return (m && spacingFrom(Number(m[1]) * (m[2] === 'px' ? 0.75 : 1))) || null;
}
