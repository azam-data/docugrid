// The page editor's arithmetic (Phase 7 part 3): points on the laid-out
// pages to pixels on screen and back, and which keys mean typing. Pure
// functions, so they can be tested without a page.

/** CSS pixels per point (96 px to the inch, 72 points to the inch). */
export const PX_PER_PT = 96 / 72;

/** Most page pictures asked for at once (the app core's own limit). */
export const MAX_SVGS = 20;

/** Where a mouse position falls on a page, in points from its top left.
 * `rect` is the page's box on screen and `size` its [width, height] in
 * points. Positions outside the page are pulled to its edge. */
export function toPoints(rect, size, clientX, clientY) {
  const [w, h] = size;
  const x = ((clientX - rect.left) / (rect.width || 1)) * w;
  const y = ((clientY - rect.top) / (rect.height || 1)) * h;
  return { x: clamp(x, 0, w), y: clamp(y, 0, h) };
}

function clamp(v, lo, hi) {
  return Math.min(hi, Math.max(lo, v));
}

/** The CSS box of a caret (`{page, x, top, bottom}` in points) on its page,
 * in pixels at `scale` pixels to the point. The caret is at least 1 px wide
 * and as tall as its line. */
export function caretStyle(at, scale = PX_PER_PT) {
  return {
    left: `${round(at.x * scale)}px`,
    top: `${round(at.top * scale)}px`,
    height: `${round(Math.max(1, at.bottom - at.top) * scale)}px`,
  };
}

/** The CSS box of one selection box (`{page, left, top, right, bottom}`). */
export function shadeStyle(box, scale = PX_PER_PT) {
  return {
    left: `${round(box.left * scale)}px`,
    top: `${round(box.top * scale)}px`,
    width: `${round(Math.max(0, box.right - box.left) * scale)}px`,
    height: `${round(Math.max(0, box.bottom - box.top) * scale)}px`,
  };
}

function round(v) {
  return Math.round(v * 100) / 100;
}

/** Selection boxes by page: a Map of page index to its boxes. */
export function boxesByPage(boxes) {
  const out = new Map();
  for (const b of boxes || []) {
    if (!out.has(b.page)) out.set(b.page, []);
    out.get(b.page).push(b);
  }
  return out;
}

/** Whether a key press would type, delete or break a line: what the page
 * editor can't do yet, so it hands over to the classic editor. Shortcuts
 * with Ctrl, Alt or the Windows key, moving keys and function keys are
 * not typing. An input method's composing keys count as typing. */
export function isTypingKey(e) {
  if (e.ctrlKey || e.metaKey || e.altKey) return false;
  if (e.isComposing || e.key === 'Process') return true;
  if (e.key === 'Enter' || e.key === 'Backspace' || e.key === 'Delete') return true;
  return typeof e.key === 'string' && [...e.key].length === 1;
}

/** The next pages to fetch: those in `wanted` (in order) that have no
 * picture or an old one, at most `max`. `pages` is the list of page states
 * (`{ url, stale }`). */
export function pagesToFetch(pages, wanted, max = MAX_SVGS) {
  const out = [];
  for (const i of wanted) {
    const p = pages[i];
    if (p && (!p.url || p.stale) && !p.loading) out.push(i);
    if (out.length >= max) break;
  }
  return out;
}
