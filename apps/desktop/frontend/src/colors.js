// The colour palette shared by the document (text and highlight), Calc (fill,
// font and sheet tabs) and charts: theme colours with tint and shade rows,
// standard colours, and the colours used most recently. Pure functions, no
// page access, so the palette can be tested.

export const HEX_RE = /^#[0-9A-F]{6}$/;

/** "#abc123" or "abc123" → "#ABC123", or null when it is not a colour. */
export function normalHex(value) {
  if (typeof value !== 'string') return null;
  let v = value.trim().toUpperCase();
  if (!v.startsWith('#')) v = `#${v}`;
  if (/^#[0-9A-F]{3}$/.test(v)) v = `#${v[1]}${v[1]}${v[2]}${v[2]}${v[3]}${v[3]}`;
  return HEX_RE.test(v) ? v : null;
}

function rgb(hex) {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function toHex([r, g, b]) {
  return `#${[r, g, b].map((x) => Math.round(Math.min(255, Math.max(0, x))).toString(16).padStart(2, '0')).join('')}`.toUpperCase();
}

/** Mixes towards white by `amount` (0..1). */
export function tint(hex, amount) {
  return toHex(rgb(hex).map((c) => c + (255 - c) * amount));
}

/** Mixes towards black by `amount` (0..1). */
export function shade(hex, amount) {
  return toHex(rgb(hex).map((c) => c * (1 - amount)));
}

/** Theme colours: the top row of the grid. */
export const THEME = [
  ['#FFFFFF', 'White'],
  ['#000000', 'Black'],
  ['#334155', 'Slate'],
  ['#E7E5E4', 'Stone'],
  ['#1D4ED8', 'Blue'],
  ['#0E7490', 'Teal'],
  ['#047857', 'Green'],
  ['#B45309', 'Amber'],
  ['#B91C1C', 'Red'],
  ['#7C3AED', 'Purple'],
];

/** Standard colours: one bright row under the theme grid. */
export const STANDARD = [
  ['#C00000', 'Dark red'],
  ['#FF0000', 'Red'],
  ['#FFC000', 'Orange'],
  ['#FFFF00', 'Yellow'],
  ['#92D050', 'Light green'],
  ['#00B050', 'Green'],
  ['#00B0F0', 'Light blue'],
  ['#0070C0', 'Blue'],
  ['#002060', 'Dark blue'],
  ['#7030A0', 'Purple'],
];

// Rows under each theme colour: three lighter, two darker. White gets five
// greys and black five lighter greys, so the first two columns are greys.
const STEPS = [
  ['Lighter 80%', (c) => tint(c, 0.8)],
  ['Lighter 60%', (c) => tint(c, 0.6)],
  ['Lighter 40%', (c) => tint(c, 0.4)],
  ['Darker 25%', (c) => shade(c, 0.25)],
  ['Darker 50%', (c) => shade(c, 0.5)],
];
const WHITE_STEPS = [0.05, 0.15, 0.25, 0.35, 0.5].map((a) => [`Darker ${Math.round(a * 100)}%`, (c) => shade(c, a)]);
const BLACK_STEPS = [0.5, 0.35, 0.25, 0.15, 0.05].map((a) => [`Lighter ${Math.round(a * 100)}%`, (c) => tint(c, a)]);

/**
 * The theme grid: 6 rows × 10 columns of { hex, name }. Row 0 is the theme
 * colour; rows 1 to 5 are its tints and shades.
 */
export function themeGrid() {
  const rows = [THEME.map(([hex, name]) => ({ hex, name }))];
  for (let r = 0; r < 5; r += 1) {
    rows.push(
      THEME.map(([hex, name], col) => {
        const steps = col === 0 ? WHITE_STEPS : col === 1 ? BLACK_STEPS : STEPS;
        const [label, f] = steps[r];
        return { hex: f(hex), name: `${name}, ${label}` };
      }),
    );
  }
  return rows;
}

export const MAX_RECENT = 10;

/** Recent colours with `hex` put first (no repeats, at most MAX_RECENT). */
export function withRecent(list, hex) {
  const c = normalHex(hex);
  if (!c) return list;
  return [c, ...list.filter((x) => x !== c)].slice(0, MAX_RECENT);
}
