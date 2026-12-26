// Track changes (Phase TC): the ends of paragraphs and list items, blocks
// without a text of their own, and how words and paragraphs look. As in
// Word, `Enter` puts an end in, and where one is taken out the text goes on
// into the next paragraph. `trackmodel.js` calls these for the steps of an
// edit. No page and no state of its own, so it is unit tested with that.
import { AttrStep, ReplaceAroundStep, replaceStep } from 'prosemirror-transform';
import { schema } from './schema.js';
import { blockLook, lookOfMarks } from './ast.js';

const { inserted, formatted } = schema.marks;

/** Whether two values from the file (plain objects, lists) are the same. */
function same(a, b) {
  if (a === b) return true;
  if (!a || !b || typeof a !== 'object' || typeof b !== 'object') return false;
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((k) => k in b && same(a[k], b[k]));
}

export const trackOf = (node) => node.attrs.track || {};

/** The part of a block's changes that is about its end (or all of it). */
export const endsOf = (node) => {
  const { inserted: put, deleted: out } = trackOf(node);
  return { ...(put && { inserted: put }), ...(out && { deleted: out }) };
};

const lookOf = (node) => (trackOf(node).formatted ? { formatted: trackOf(node).formatted } : {});

const isOwn = (node, who) => trackOf(node).inserted?.author === who.author && !trackOf(node).deleted;

function setTrack(tr, pos, track) {
  const next = Object.keys(track).length ? track : null;
  if (!same(tr.doc.nodeAt(pos).attrs.track, next)) tr.setNodeAttribute(pos, 'track', next);
}

/** The blocks from `from` to `to` that end there, each `{ node, pos, whole }`:
 * texts, and blocks without one. A text can start before `from`. */
export function endsIn(doc, from, to) {
  const out = [];
  if (from === to) return out;
  doc.nodesBetween(from, to, (node, pos) => {
    if (!node.isTextblock && !node.isAtom) return true;
    const end = pos + node.nodeSize - 1;
    if (node.isBlock && end >= from && end < to && (node.isTextblock || pos >= from)) out.push({ node, pos, whole: pos >= from });
    return false;
  });
  return out;
}

// ---------------------------------------------------------------- taking out

/** The text right before (`dir` -1) or after (1) the one at `pos`, in the
 * same section with no other block between: where it starts, or null. */
function besides(doc, pos, dir) {
  let at = dir > 0 ? pos + doc.nodeAt(pos).nodeSize : pos;
  for (;;) {
    const $at = doc.resolve(at);
    const next = dir > 0 ? $at.nodeAfter : $at.nodeBefore;
    if (next?.isTextblock) return dir > 0 ? at : at - next.nodeSize;
    if (next ? next.isAtom : $at.parent.type.spec.isolating) return null;
    at += dir;
  }
}

/** Joins the text at `pos` with the next one, whose end it then has. */
function joinNext(tr, pos) {
  const next = besides(tr.doc, pos, 1);
  if (next === null) return false;
  const [a, b] = [tr.doc.nodeAt(pos), tr.doc.nodeAt(next)];
  const step = replaceStep(tr.doc, pos + a.nodeSize - 1, next + 1);
  const joined = step?.apply(tr.doc).doc?.nodeAt(pos);
  if (joined?.content.size !== a.content.size + b.content.size) return false;
  tr.step(step);
  setTrack(tr, pos, { ...lookOf(a), ...endsOf(b) });
  return true;
}

/** Takes the empty text at `pos` out, with the item or list that has only
 * it, if that is no more than `size` from `from` on. */
function dropLine(tr, pos, from, size) {
  const $pos = tr.doc.resolve(pos);
  let [a, b] = [pos, pos + tr.doc.nodeAt(pos).nodeSize];
  for (let d = $pos.depth; $pos.node(d).childCount === 1 && !$pos.node(d).type.spec.isolating; d -= 1) [a, b] = [$pos.before(d), $pos.after(d)];
  if (a < from || b > from + size || tr.doc.resolve(a).parent.type === schema.nodes.list_item) return false;
  tr.delete(a, b);
  return true;
}

/** Takes the blocks `ends` (from `endsIn`, before the last steps of `tr`
 * from `mark` on took their words) out as a tracked change; what `who` put
 * in while tracked just goes. They are in the `size` from `from` on. */
export function takeEnds(tr, ends, mark, who, from, size) {
  for (const { pos: before, whole } of [...ends].reverse()) {
    const pos = tr.mapping.slice(mark).map(before);
    const node = tr.doc.nodeAt(pos);
    if (trackOf(node).deleted) continue;
    const own = isOwn(node, who);
    const gone = whole && !node.content.size;
    const last = size - (tr.docs[mark] ?? tr.doc).content.size + tr.doc.content.size;
    if (node.isAtom && own) {
      tr.delete(pos, pos + node.nodeSize);
      continue;
    }
    if (node.isTextblock) {
      if (own && ((gone && dropLine(tr, pos, from, last)) || joinNext(tr, pos))) continue;
      // An empty line after an end of one's own: that end goes.
      const previous = gone ? besides(tr.doc, pos, -1) : null;
      if (previous !== null && isOwn(tr.doc.nodeAt(previous), who) && joinNext(tr, previous)) continue;
    }
    setTrack(tr, pos, { ...trackOf(node), deleted: who });
  }
}

// ---------------------------------------------------------------- putting in

/** After a step on text put `size` in at `at`: each end in it is new, put
 * in by `who` (null: not tracked), and the text it goes on into has the
 * end `ends`. */
export function settleEnds(tr, at, size, ends, who) {
  const mine = who ? { inserted: who } : {};
  for (const { node, pos, whole } of endsIn(tr.doc, at, at + size)) setTrack(tr, pos, { ...(whole ? {} : lookOf(node)), ...mine });
  const $end = tr.doc.resolve(at + size);
  if ($end.parent.isTextblock) setTrack(tr, $end.before(), { ...lookOf($end.parent), ...ends });
}

/** After whole blocks were put in from `from` to `to`: they are new, but
 * for what was deleted already. */
export function putBlocks(tr, from, to, who) {
  for (const { node, pos } of endsIn(tr.doc, from, to)) if (!trackOf(node).deleted) setTrack(tr, pos, { inserted: who });
}

// ---------------------------------------------------------------- looks

/** After words in `before` got or lost marks from `from` to `to`: how they
 * looked is kept with them, until they look so again. */
export function trackWordLooks(tr, before, from, to, who) {
  const changes = [];
  before.nodesBetween(from, to, (old, pos) => {
    if (!old.isText) return;
    const oldLook = lookOfMarks(old.marks);
    tr.doc.nodesBetween(Math.max(from, pos), Math.min(to, pos + old.nodeSize), (node, at) => {
      if (!node.isText || inserted.isInSet(node.marks)?.attrs.author === who.author) return;
      const look = lookOfMarks(node.marks);
      if (same(look, oldLook)) return;
      const mark = formatted.isInSet(node.marks);
      const was = mark ? mark.attrs.was : oldLook;
      const range = [Math.max(from, pos, at), Math.min(to, pos + old.nodeSize, at + node.nodeSize)];
      if (same(was, look)) changes.push(() => mark && tr.removeMark(...range, formatted));
      else if (mark?.attrs.author !== who.author) changes.push(() => tr.addMark(...range, formatted.create({ ...who, was })));
    });
  });
  changes.forEach((change) => change());
}

/** Where `step` changes only how one block looks, else null. */
function restyled(step) {
  if (step instanceof AttrStep) return step.pos;
  const around = step instanceof ReplaceAroundStep && step.gapFrom === step.from + 1 && step.gapTo === step.to - 1;
  return around && step.insert === 1 && step.slice.size === 2 ? step.from : null;
}

/** Whether all that is in the text is `who`'s own, its end too. */
function isNew(node, who) {
  let own = isOwn(node, who);
  node.forEach((child) => {
    own = own && inserted.isInSet(child.marks)?.attrs.author === who.author;
  });
  return own;
}

/** After `step` on `before` changed how a paragraph, heading or list looks:
 * as for words. Its other changes stay whatever the step made of them. */
export function trackBlockLook(tr, before, step, who) {
  const pos = restyled(step);
  const old = pos === null ? null : before.nodeAt(pos);
  const node = old && tr.doc.nodeAt(pos);
  const was = old && blockLook(old);
  const look = node && blockLook(node);
  if (!was || !look || (was.as.type === 'list') !== (look.as.type === 'list')) return;
  let track = trackOf(old).formatted;
  if (!same(was, look) && !isNew(old, who)) {
    if (same(track?.was, look)) track = null;
    else if (track?.author !== who.author) track = { ...who, was: track?.was ?? was };
  }
  setTrack(tr, pos, { ...endsOf(old), ...(track && { formatted: track }) });
}
