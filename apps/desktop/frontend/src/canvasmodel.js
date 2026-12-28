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
