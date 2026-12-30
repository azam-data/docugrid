// Free-layout pages (Phase 14): the sums of the canvas, with no page.
//
// Lengths are whole tenths of a millimetre, as in Rust's `Rect`
// (crates/docugrid-ast/src/canvas.rs). A page's frames run from the back to
// the front (layers); the section's blocks are the reading order, and a
// frame's blocks stand together in it.

/** How near, in tenths of a mm, an edge must come to a line to snap to it. */
export const SNAP_TOLERANCE = 20;
/** The grid that frames snap to when no line is near: 5 mm. */
export const GRID = 50;
/** Smallest side of a frame: 2 mm, as in Rust. */
export const MIN_SIDE = 20;

const AXES = {
  x: { pos: 'x', size: 'w', page: 'w' },
  y: { pos: 'y', size: 'h', page: 'h' },
};

/** The lines a frame's edges can snap to along one axis: the page's edges
 * and middle, its margins, and the edges and middles of the other frames. */
export function snapLines(axis, page, others = [], margins = null) {
  const a = AXES[axis];
  const lines = [0, page[a.page] / 2, page[a.page]];
  if (margins) {
    const [lo, hi] = axis === 'x' ? [margins.left, margins.right] : [margins.top, margins.bottom];
    lines.push(lo, page[a.page] - hi);
  }
  for (const r of others) lines.push(r[a.pos], r[a.pos] + r[a.size] / 2, r[a.pos] + r[a.size]);
  return [...new Set(lines.map(Math.round))].sort((p, q) => p - q);
}

/** The shift that brings one of `edges` onto the nearest of `lines`, within
 * `tolerance`: `{ shift, at }`, or null. */
function nearest(edges, lines, tolerance) {
  let best = null;
  for (const e of edges) {
    for (const l of lines) {
      const d = l - e;
      if (Math.abs(d) <= tolerance && (!best || Math.abs(d) < Math.abs(best.shift))) best = { shift: d, at: l };
    }
  }
  return best;
}

function grid(v, step) {
  return step > 0 ? Math.round(v / step) * step : Math.round(v);
}

/**
 * Snaps a frame being moved. Each axis snaps its left (top), middle or right
 * (bottom) edge to the nearest line; with none near, its corner goes to the
 * grid. Holding Alt on the screen passes `{ free: true }`: no snapping.
 * Returns `{ rect, guides }`: guides are the lines snapped to, to draw.
 */
export function snapMove(rect, { page, others = [], margins = null, gridStep = GRID, tolerance = SNAP_TOLERANCE, free = false }) {
  const out = { ...rect };
  const guides = [];
  for (const axis of ['x', 'y']) {
    const a = AXES[axis];
    if (free) {
      out[a.pos] = Math.round(out[a.pos]);
      continue;
    }
    const p = rect[a.pos];
    const s = rect[a.size];
    const hit = nearest([p, p + s / 2, p + s], snapLines(axis, page, others, margins), tolerance);
    if (hit) {
      out[a.pos] = Math.round(p + hit.shift);
      guides.push({ axis, at: hit.at });
    } else {
      out[a.pos] = grid(p, gridStep);
    }
  }
  return { rect: out, guides };
}

/**
 * Snaps a frame being resized by `handle` (`n`, `s`, `e`, `w` or two of
 * them, as `nw`): only the edges that move snap, and the frame never gets
 * smaller than [MIN_SIDE]. With `keepRatio` (Shift on the screen, or a
 * picture's corner) the width and height keep the ratio they had at `start`.
 */
export function snapResize(rect, handle, { page, others = [], margins = null, gridStep = GRID, tolerance = SNAP_TOLERANCE, free = false, keepRatio = false, start = rect }) {
  let { x, y, w, h } = rect;
  const guides = [];
  const lines = { x: snapLines('x', page, others, margins), y: snapLines('y', page, others, margins) };
  const snapEdge = (axis, edge) => {
    if (free) return Math.round(edge);
    const hit = nearest([edge], lines[axis], tolerance);
    if (hit) {
      guides.push({ axis, at: hit.at });
      return hit.at;
    }
    return grid(edge, gridStep);
  };
  if (handle.includes('w')) {
    const right = x + w;
    x = Math.min(snapEdge('x', x), right - MIN_SIDE);
    w = right - x;
  } else if (handle.includes('e')) {
    w = Math.max(snapEdge('x', x + w) - x, MIN_SIDE);
  }
  if (handle.includes('n')) {
    const bottom = y + h;
    y = Math.min(snapEdge('y', y), bottom - MIN_SIDE);
    h = bottom - y;
  } else if (handle.includes('s')) {
    h = Math.max(snapEdge('y', y + h) - y, MIN_SIDE);
  }
  if (keepRatio && start.w > 0 && start.h > 0) {
    const ratio = start.w / start.h;
    const sides = (handle.includes('e') || handle.includes('w')) && (handle.includes('n') || handle.includes('s'));
    // The side that moved most leads; the other follows it.
    if (!sides && (handle === 'n' || handle === 's')) w = Math.max(Math.round(h * ratio), MIN_SIDE);
    else if (!sides || Math.abs(w - start.w) / start.w >= Math.abs(h - start.h) / start.h) {
      const nh = Math.max(Math.round(w / ratio), MIN_SIDE);
      if (handle.includes('n')) y += h - nh;
      h = nh;
    } else {
      const nw = Math.max(Math.round(h * ratio), MIN_SIDE);
      if (handle.includes('w')) x += w - nw;
      w = nw;
    }
    // A kept ratio is worth more than a snapped line.
    guides.length = 0;
  }
  return { rect: { x, y, w, h }, guides };
}

/** Moves the frame at `index` in the layers: `front`, `back`, `forward` (one
 * up) or `backward` (one down). Returns a new list. */
export function moveLayer(frames, index, where) {
  const list = [...frames];
  const [f] = list.splice(index, 1);
  const to = { front: list.length, back: 0, forward: Math.min(index + 1, list.length), backward: Math.max(index - 1, 0) }[where];
  if (to === undefined) throw new Error(`unknown layer move ${where}`);
  list.splice(to, 0, f);
  return list;
}

/** The frames that hold blocks, in reading order: `[{ page, frame }]`. */
export function readingOrder(canvas, blockIds) {
  const at = new Map(blockIds.map((id, i) => [id, i]));
  const found = [];
  canvas.pages.forEach((p, page) => {
    for (const frame of p.frames) {
      if (frame.content.type === 'blocks') found.push({ page, frame, first: at.get(frame.content.blocks[0]) ?? Infinity });
    }
  });
  return found.sort((a, b) => a.first - b.first).map(({ page, frame }) => ({ page, frame }));
}

/**
 * Moves a frame `delta` places (-1 earlier, +1 later) in the reading order:
 * its run of blocks goes before or after the next frame's run. Returns the
 * section's block ids in their new order, or the same list when it can't
 * move.
 */
export function moveInReading(canvas, blockIds, frameId, delta) {
  const order = readingOrder(canvas, blockIds);
  const i = order.findIndex((o) => o.frame.id === frameId);
  const j = i + delta;
  if (i < 0 || j < 0 || j >= order.length) return blockIds;
  const runs = order.map((o) => o.frame.content.blocks);
  [runs[i], runs[j]] = [runs[j], runs[i]];
  return runs.flat();
}

/** Every frame of `canvas` that a frame `id` overlaps, on its page. */
export function overlapping(canvas, id) {
  for (const p of canvas.pages) {
    const me = p.frames.find((f) => f.id === id);
    if (me) return p.frames.filter((f) => f !== me && overlaps(f.rect, me.rect));
  }
  return [];
}

export function overlaps(a, b) {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

// ---------------------------------------------------------- frames and their blocks

const holdsBlocks = (frame) => frame.content.type === 'blocks';
const isShape = (frame) => frame.content.type === 'shape';

/** The frame that names the blocks `frame` shows (itself, unless its text
 * comes from another: `linked`), and how many links it is after it. */
export function headOf(canvas, frame) {
  const all = new Map(canvas.pages.flatMap((p) => p.frames).map((f) => [f.id, f]));
  let head = frame;
  let links = 0;
  while (head.content.type === 'linked' && all.has(head.content.from) && links < all.size) {
    head = all.get(head.content.from);
    links += 1;
  }
  return { head, links };
}

/** The frames that the text of `frame` runs through, first to last, each
 * `{ page, frame }`: only itself when it is not linked. */
export function chainOf(canvas, frame) {
  const after = new Map();
  const at = new Map();
  canvas.pages.forEach((p, page) => {
    for (const f of p.frames) {
      at.set(f.id, { page, frame: f });
      if (f.content.type === 'linked') after.set(f.content.from, f.id);
    }
  });
  const chain = [];
  for (let id = headOf(canvas, frame).head.id; at.has(id) && chain.length < at.size; id = after.get(id)) chain.push(at.get(id));
  return chain;
}

/** The place in `chain` of the frame nearest to point `p` of page `page`,
 * or -1 when none of them is on it. */
export function nearestInChain(chain, page, p) {
  let best = -1;
  let least = Infinity;
  chain.forEach(({ page: on, frame: { rect } }, i) => {
    if (on !== page) return;
    const far = Math.hypot(Math.max(rect.x - p.x, 0, p.x - rect.x - rect.w), Math.max(rect.y - p.y, 0, p.y - rect.y - rect.h));
    if (far < least) [best, least] = [i, far];
  });
  return best;
}

/** `canvas` with the frames that share the text of frame `id` as wide as it,
 * with the same space round the text: their text is set in one width. */
export function evenChain(canvas, id) {
  const lead = canvas.pages.flatMap((p) => p.frames).find((f) => f.id === id);
  const mine = new Set(chainOf(canvas, lead).map(({ frame }) => frame.id));
  const even = ({ inset, ...f }) => ({ ...f, rect: { ...f.rect, w: lead.rect.w }, ...(lead.inset ? { inset: lead.inset } : {}) });
  return { ...canvas, pages: canvas.pages.map((p) => ({ ...p, frames: p.frames.map((f) => (f.id !== id && mine.has(f.id) ? even(f) : f)) })) };
}

/** The frames without `id`. The frame its text ran on to takes its place, as
 * `without_frame` in canvas.rs. */
export function withoutFrame(canvas, id) {
  const gone = canvas.pages.flatMap((p) => p.frames).find((f) => f.id === id);
  const next = (f) => (f.content.type === 'linked' && f.content.from === id ? { ...f, content: gone.content } : f);
  return { ...canvas, pages: canvas.pages.map((p) => ({ ...p, frames: p.frames.filter((f) => f.id !== id).map(next) })) };
}

/** `pages` without the linked frames whose text is gone. */
function dropEmptyChains(pages) {
  const canvas = { pages };
  return pages.map((p) => ({ ...p, frames: p.frames.filter((f) => headOf(canvas, f).head.content.type !== 'linked') }));
}
const sameList = (a, b) => a.length === b.length && a.every((x, i) => x === b[i]);

/**
 * The frames after the section's blocks changed to `ids` (its reading
 * order), so that every block is again in one frame and a frame's blocks
 * stand together, as Rust asks. A block in no frame yet (Enter, a paste)
 * goes in the frame of the block before it, or else of the one after; so
 * does one moved in among another frame's. A frame whose blocks are all
 * gone goes too. `waits(id)`: an empty line that only the editor has. With
 * no frame to go in, blocks get one of their own, `spare(blocks)`. The same
 * canvas comes back when nothing had to change.
 */
export function fitBlocks(canvas, ids, { waits = () => false, spare }) {
  const owner = new Map();
  for (const page of canvas.pages) for (const f of page.frames) if (holdsBlocks(f)) for (const b of f.content.blocks) owner.set(b, f.id);
  const runs = new Map();
  let now = null;
  let loose = [];
  for (const id of ids) {
    let to = owner.get(id);
    if (to === undefined && waits(id)) continue;
    // In no frame, or its own frame's blocks ended before this one.
    if (to === undefined || (to !== now && runs.has(to))) to = now;
    if (to === null) {
      loose.push(id);
      continue;
    }
    if (to !== now) {
      runs.set(to, loose);
      loose = [];
      now = to;
    }
    runs.get(to).push(id);
  }
  let changed = false;
  let pages = canvas.pages.map((page) => {
    const frames = [];
    for (const f of page.frames) {
      const blocks = holdsBlocks(f) ? runs.get(f.id) : null;
      if (blocks === null || (blocks && sameList(blocks, f.content.blocks))) {
        frames.push(f);
        continue;
      }
      changed = true;
      if (blocks) frames.push({ ...f, content: { type: 'blocks', blocks } });
    }
    return { ...page, frames };
  });
  if (changed) pages = dropEmptyChains(pages);
  if (loose.length) {
    changed = true;
    pages[0].frames.push(spare(loose));
  }
  return changed ? { ...canvas, pages } : canvas;
}

/** The pairs of `frames` (one page's) whose layers and reading order
 * disagree where they overlap, `{ under, over }`: the frame read first is
 * drawn under the other, whatever the layers say. As `draw_plan` in
 * canvas.rs. `canvas`: where linked frames find the one they go on from. */
export function clashes(frames, blockIds, canvas = { pages: [{ frames }] }) {
  const at = new Map(blockIds.map((id, i) => [id, i]));
  const place = new Map(frames.map((f) => [f, headOf(canvas, f)]));
  const read = (f) => at.get(place.get(f).head.content.blocks?.[0]) ?? Infinity;
  const layer = new Map(frames.map((f, i) => [f, i]));
  const content = frames.filter((f) => !isShape(f)).sort((a, b) => read(a) - read(b) || place.get(a).links - place.get(b).links);
  const out = [];
  content.forEach((a, i) => {
    for (const b of content.slice(i + 1)) if (layer.get(a) > layer.get(b) && overlaps(a.rect, b.rect)) out.push({ under: a.id, over: b.id });
  });
  // A shape is written between two frames: over those below it, under those
  // above it.
  const slots = [];
  for (const s of frames.filter(isShape)) {
    let lo = 0;
    let hi = content.length;
    content.forEach((c, k) => {
      if (!overlaps(c.rect, s.rect)) return;
      if (layer.get(c) < layer.get(s)) lo = Math.max(lo, k + 1);
      else hi = Math.min(hi, k);
    });
    for (const o of slots) if (overlaps(o.frame.rect, s.rect)) lo = Math.max(lo, o.slot);
    if (lo > hi) {
      if (content[hi]) out.push({ under: s.id, over: content[hi].id });
      lo = hi;
    }
    slots.push({ frame: s, slot: lo });
  }
  return out;
}

// ---------------------------------------------------------- the mouse

/** How far `p` is outside the line from corner to corner of `r`. */
function offLine(p, r) {
  const long = r.w * r.w + r.h * r.h;
  const t = long ? Math.max(0, Math.min(1, ((p.x - r.x) * r.w + (p.y - r.y) * r.h) / long)) : 0;
  return Math.hypot(p.x - r.x - t * r.w, p.y - r.y - t * r.h);
}

/** Where `p` is on frame `f`: 'edge' (its border, or anywhere on a filled
 * shape), 'inside', or null when it is not on it. A shape without a fill is
 * open: a click in its middle goes to what is under it. `slack`: how near to
 * the border counts as on it. */
function partAt(f, p, slack) {
  const { x, y, w, h } = f.rect;
  const shape = f.content.type === 'shape' && f.content.shape;
  if (shape === 'line') return offLine(p, f.rect) <= slack ? 'edge' : null;
  // How far inside the nearest side.
  const depth = Math.min(p.x - x, x + w - p.x, p.y - y, y + h - p.y);
  if (depth < -slack) return null;
  if (shape) return f.fill || depth <= slack ? 'edge' : null;
  // A thin frame keeps room to click in its text.
  return depth <= Math.min(slack, Math.min(w, h) / 6) ? 'edge' : 'inside';
}

/** The frame in front at point `p`, `{ frame, part }`, or null. */
export function frameAt(frames, p, slack = 0) {
  for (const frame of [...frames].reverse()) {
    const part = partAt(frame, p, slack);
    if (part) return { frame, part };
  }
  return null;
}

/** The rectangle drawn from `from` to `to`, both ends snapped as a resized
 * frame's edges are; with `keepRatio` (Shift) a square, or for a `line` a
 * level or upright one. */
export function drawnRect(from, to, options, line = false) {
  const { keepRatio, ...rest } = options;
  const start = snapResize({ x: from.x, y: from.y, w: MIN_SIDE * 2, h: MIN_SIDE * 2 }, 'nw', rest).rect;
  const end = { ...to };
  if (keepRatio) {
    const [dx, dy] = [to.x - start.x, to.y - start.y];
    if (line) {
      if (Math.abs(dx) > Math.abs(dy)) end.y = start.y;
      else end.x = start.x;
    } else {
      const side = Math.max(Math.abs(dx), Math.abs(dy));
      end.x = start.x + side * (dx < 0 ? -1 : 1);
      end.y = start.y + side * (dy < 0 ? -1 : 1);
    }
  }
  const snapped = snapResize({ x: Math.min(start.x, end.x), y: Math.min(start.y, end.y), w: Math.abs(end.x - start.x), h: Math.abs(end.y - start.y) }, `${end.y < start.y ? 'n' : 's'}${end.x < start.x ? 'w' : 'e'}`, rest);
  if (line) {
    // A line may be flat; it runs from the top left to the bottom right.
    const { rect } = snapped;
    if (Math.abs(end.y - start.y) < MIN_SIDE) Object.assign(rect, { y: start.y, h: 0 });
    else if (Math.abs(end.x - start.x) < MIN_SIDE) Object.assign(rect, { x: start.x, w: 0 });
  }
  return snapped;
}

// ---------------------------------------------------------- new frames

/** What can be drawn, with the size a click gives it (tenths of a mm). */
export const KINDS = {
  text: { label: 'Text', size: [800, 400] },
  image: { label: 'Picture', size: [800, 600] },
  chart: { label: 'Chart', size: [1200, 800] },
  table: { label: 'Table', size: [1200, 600] },
  equation: { label: 'Equation', size: [800, 200] },
  rectangle: { label: 'Rectangle', size: [600, 400] },
  rounded_rectangle: { label: 'Rounded rectangle', size: [600, 400] },
  ellipse: { label: 'Ellipse', size: [500, 500] },
  line: { label: 'Line', size: [800, 0] },
};

const SHAPE_FILL = '#DBEAFE';
const SHAPE_LINE = { color: '#1F4E79', width: 5 };
/** The space round the text of a new text frame: 2 mm. */
const TEXT_INSET = 20;

/** A new frame of `kind` at `rect`, holding `blocks` unless it is a shape. */
export function newFrame(kind, id, rect, blocks = []) {
  if (blocks.length) return { id, rect, ...(kind === 'text' ? { inset: TEXT_INSET } : {}), content: { type: 'blocks', blocks } };
  return { id, rect, ...(kind === 'line' ? { line: { ...SHAPE_LINE } } : { fill: SHAPE_FILL }), content: { type: 'shape', shape: kind } };
}

/** The rectangle for a frame of `kind` put in with no drag: at `at`, or in
 * the middle of the page. `ratio`: a picture's width to its height. */
export function usualRect(kind, page, { at = null, ratio = 0 } = {}) {
  let [w, h] = KINDS[kind].size;
  if (ratio > 0) h = Math.round(w / ratio);
  const fits = Math.min(1, (page.w * 0.9) / w, h ? (page.h * 0.9) / h : 1);
  w = Math.max(Math.round(w * fits), MIN_SIDE);
  h = h && Math.max(Math.round(h * fits), MIN_SIDE);
  if (at) return { x: Math.round(at.x), y: Math.round(at.y), w, h };
  return { x: Math.round((page.w - w) / 2), y: Math.round((page.h - h) / 2), w, h };
}

/** How far, in tenths of a mm, an arrow key moves a frame: 1 mm, with Shift
 * a step of the grid, with Ctrl 0.1 mm. Null for another key. */
export function nudge({ key, shiftKey = false, ctrlKey = false }) {
  const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[key];
  if (!way) return null;
  const by = ctrlKey ? 1 : shiftKey ? GRID : 10;
  return { x: way[0] * by, y: way[1] * by };
}
