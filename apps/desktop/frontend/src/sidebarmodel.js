// Sidebars, pull quotes and key figures (Phase 14) without the window:
// `Sidebar` of the app core (crates/docugrid-ast, sidebar.rs), kept the same
// way: only what is set.

/** Limits as in sidebar.rs, in tenths of a mm. */
export const WIDTH = [250, 1500];
export const INSET = [0, 200];
export const LINE = [0, 50];

/** What the text of a box can be, as `[value, name, tip]`. */
export const TEXTS = [
  ['normal', 'Normal', 'Text as in the report'],
  ['quote', 'Quote', 'Larger, in the colour of headings, and slanted when the font has italics'],
  ['key_figure', 'Key figure', 'The first paragraph very large, for the figure; the next ones say what it is'],
];

/** What each Insert button puts in, with `color` the report's own for
 * headings. */
export function newSidebar(kind, color = '#0B3D6B') {
  const line = { color, width: 5 };
  if (kind === 'sidebar') return { side: 'right', width: 600, fill: '#EEF3F8', inset: 40 };
  return { side: 'right', width: 600, text: kind, line, inset: 20 };
}

const COLOR = /^#[0-9a-fA-F]{6}$/;
const within = (v, [low, high]) => Number.isInteger(v) && v >= low && v <= high;

/** `box` as the app core would keep it, its keys always in the same order,
 * or null when it is none. */
export function cleanSidebar(box) {
  if (!box || typeof box !== 'object' || !within(box.width, WIDTH)) return null;
  const { fill, line } = box;
  return {
    side: box.side === 'left' ? 'left' : 'right',
    width: box.width,
    ...(TEXTS.slice(1).some(([t]) => t === box.text) && { text: box.text }),
    ...(COLOR.test(fill) && { fill }),
    ...(line && COLOR.test(line.color) && within(line.width, [1, LINE[1]]) && { line: { color: line.color, width: line.width } }),
    ...(within(box.inset, [1, INSET[1]]) && { inset: box.inset }),
  };
}

/** The same from the JSON that a copied block has with it. */
export function readSidebar(json) {
  try {
    return cleanSidebar(JSON.parse(json));
  } catch {
    return null;
  }
}

export const sameSidebar = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

/** The box that `boxes[at]` is in, where `boxes` are those of a section's
 * blocks (null: in none): `[from, to)`, or null. */
export function sidebarRun(boxes, at) {
  const box = boxes[at];
  if (!box) return null;
  let from = at;
  let to = at + 1;
  while (from > 0 && sameSidebar(boxes[from - 1], box)) from -= 1;
  while (to < boxes.length && sameSidebar(boxes[to], box)) to += 1;
  return [from, to];
}
