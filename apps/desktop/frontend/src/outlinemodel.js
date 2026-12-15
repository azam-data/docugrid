// Where an outline move takes a block. Pure functions over each section's
// list of heading levels (0 for a block that is not a heading), so they can
// be tested without an editor.
//
// - A block that is not a heading moves one block up or down.
// - A heading moves with everything under it (up to the next heading of the
//   same or a higher level). It steps past a neighbouring heading of its own
//   level together with that heading's content, or past one other block.
// - At the top or bottom of a section, the block (or heading run) moves to
//   the end of the previous section or the start of the next one, unless it
//   is everything in its section (a section keeps at least one block).

/** End (exclusive) of the run that block `i` moves with. */
export function runEnd(levels, i) {
  const level = levels[i];
  if (!level) return i + 1;
  let j = i + 1;
  while (j < levels.length && !(levels[j] && levels[j] <= level)) j += 1;
  return j;
}

/**
 * The units a heading of `level` steps over, as [start, end) pairs: each
 * heading of the same level with everything under it, and every other block
 * (text, a higher-level heading, a deeper heading outside such a run) alone.
 */
export function unitsFor(levels, level) {
  const units = [];
  let i = 0;
  while (i < levels.length) {
    if (levels[i] === level) {
      const end = runEnd(levels, i);
      units.push([i, end]);
      i = end;
    } else {
      units.push([i, i + 1]);
      i += 1;
    }
  }
  return units;
}

/**
 * Plans moving block `i` of section `si` one step (`dir` -1 up, +1 down).
 * Returns { from: { section, start, end }, to: { section, index } }, where
 * `index` counts blocks in the target section after the run is taken out,
 * or { error } when it cannot move.
 */
export function planMove(sections, si, i, dir) {
  const levels = sections[si];
  if (!levels || i < 0 || i >= levels.length) return { error: 'There is no such block.' };
  const level = levels[i];
  const end = runEnd(levels, i);
  const from = { section: si, start: i, end };
  const units = level ? unitsFor(levels, level) : levels.map((_, k) => [k, k + 1]);
  const at = units.findIndex(([s]) => s === i);
  if (dir < 0 && at > 0) return { from, to: { section: si, index: units[at - 1][0] } };
  if (dir > 0 && at >= 0 && at < units.length - 1) {
    const [ns, ne] = units[at + 1];
    return { from, to: { section: si, index: i + (ne - ns) } };
  }
  // Out of the section.
  const whole = i === 0 && end === levels.length;
  const target = si + dir;
  if (target < 0 || target >= sections.length) {
    return { error: dir < 0 ? 'This is already at the top of the report.' : 'This is already at the end of the report.' };
  }
  if (whole) return { error: 'A section keeps at least one block. Move the section, or add a block to it first.' };
  return { from, to: { section: target, index: dir < 0 ? sections[target].length : 0 } };
}

/** The text an outline row shows for a block (first 40 characters). */
export function shortText(text, max = 40) {
  const t = (text || '').replace(/\s+/g, ' ').trim();
  return t.length > max ? `${t.slice(0, max - 1)}…` : t;
}
