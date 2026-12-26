// Track changes (Phase TC): turns an edit of the report's text into a
// tracked one. What is taken out stays, marked `deleted`; what is put in is
// marked `inserted`. One's own words that are still a tracked change just
// go. No page and no state of its own, so it is unit tested.
import { Fragment, Slice } from 'prosemirror-model';
import { NodeSelection, Selection, TextSelection } from 'prosemirror-state';
import { AddMarkStep, RemoveMarkStep, ReplaceStep } from 'prosemirror-transform';
import { schema } from './schema.js';
import { endsIn, endsOf, putBlocks, settleEnds, takeEnds, trackBlockLook, trackOf, trackWordLooks } from './trackblocks.js';

/** The author when the user has given no name (as `NO_NAME` in the app
 * core's `find_ops.rs`). */
export const NO_NAME = 'Author';

/** Letters typed one after the other are one change until this long after
 * its first. */
const ONE_CHANGE_MS = 10 * 60 * 1000;

const { inserted, deleted, formatted } = schema.marks;
const CHANGES = [inserted, deleted, formatted];

export const isDeleted = (node) => Boolean(deleted.isInSet(node.marks));

/** Whether all of a block was taken out: its end, and the words left in it. */
export function isGone(node) {
  if (node.isTextblock || node.isAtom) return Boolean(trackOf(node).deleted) && node.children.every(isDeleted);
  return node.childCount > 0 && node.children.every(isGone);
}

/** A command for Backspace (`dir` -1) or Delete (1) beside a table or the
 * like that was taken out already: the cursor goes past it. */
export const passGone = (dir) => (state, dispatch) => {
  const { $head, empty } = state.selection;
  if (!empty || !$head.parent.isTextblock || $head.parentOffset !== (dir < 0 ? 0 : $head.parent.content.size)) return false;
  let depth = $head.depth;
  let $edge;
  let node;
  do {
    $edge = state.doc.resolve(dir < 0 ? $head.before(depth) : $head.after(depth));
    node = dir < 0 ? $edge.nodeBefore : $edge.nodeAfter;
    depth -= 1;
  } while (!node && depth > 1);
  if (!node?.isAtom || !isGone(node)) return false;
  const past = Selection.findFrom(state.doc.resolve($edge.pos + dir * node.nodeSize), dir, true);
  if (past && dispatch) dispatch(state.tr.setSelection(past).scrollIntoView());
  return true;
};

/** The text of `node` without what is deleted. */
export function liveText(node) {
  if (node.isText) return isDeleted(node) ? '' : node.text;
  let text = '';
  node.forEach((child) => {
    text += liveText(child);
  });
  return text;
}

/** `content` with `change` on each inline (null for none); `keep` says
 * which keep the changes they have. */
function marked(content, change, keep = () => false) {
  const out = [];
  content.forEach((node) => {
    if (!node.isInline) out.push(node.copy(marked(node.content, change, keep)));
    else if (keep(node)) out.push(node);
    else {
      const plain = node.marks.filter((mark) => !CHANGES.includes(mark.type));
      out.push(node.mark(change ? change.addToSet(plain) : plain));
    }
  });
  return Fragment.from(out);
}

const markedSlice = (slice, ...how) => new Slice(marked(slice.content, ...how), slice.openStart, slice.openEnd);

/** A slice to copy: what is deleted stays behind, but a paragraph that the
 * slice cuts is there, and so are the lines around its text. */
export function withoutDeleted(slice) {
  const live = (content, openStart, openEnd) => {
    const out = [];
    content.forEach((node, _at, i) => {
      if (node.isInline) {
        if (!isDeleted(node)) out.push(node);
        return;
      }
      const [start, end] = [i === 0 ? openStart : 0, i === content.childCount - 1 ? openEnd : 0];
      if (!start && !end && isGone(node)) return;
      const inner = live(node.content, Math.max(0, start - 1), Math.max(0, end - 1));
      out.push(node.type.create(node.attrs.track ? { ...node.attrs, track: null } : node.attrs, inner, node.marks));
    });
    return Fragment.from(out);
  };
  return new Slice(live(slice.content, slice.openStart, slice.openEnd), slice.openStart, slice.openEnd);
}

/** The inlines from `from` to `to`, each `{ node, from, to }`. */
function inlinesIn(doc, from, to) {
  const out = [];
  if (from === to) return out;
  doc.nodesBetween(from, to, (node, pos) => {
    if (node.isInline) out.push({ node, from: Math.max(from, pos), to: Math.min(to, pos + node.nodeSize) });
  });
  return out;
}

/** The deleted words that stay in the text although the edit took them out:
 * where they are in the text as the edit would have made it, and how long
 * they are. Moves places from that text to the one with them. */
class Kept {
  at = [];

  /** `pos` there; `side` 1 is after what stays at `pos`, -1 before. */
  map(pos, side = 1) {
    return this.at.reduce((p, k) => (k.pos < pos || (k.pos === pos && side > 0) ? p + k.size : p), pos);
  }

  mapResult(pos, side) {
    return { pos: this.map(pos, side), deleted: false, deletedBefore: false, deletedAfter: false, deletedAcross: false };
  }

  /** The edit made `step`, which left `size` more behind at `from`. */
  follow(step, from = 0, size = 0) {
    const moved = step.getMap();
    this.at = this.at
      .filter(({ pos }) => !moved.mapResult(pos, -1).deletedAcross)
      .map((k) => ({ pos: moved.map(k.pos, -1), size: k.size }));
    if (size) this.at.push({ pos: from, size });
  }
}

/** The mark for a change made now at `places` in `doc`: that of the letters
 * next to one when they are part of the same change. */
function changeAt(type, doc, who, ...places) {
  for (const $pos of places.map((pos) => doc.resolve(pos))) {
    for (const node of [$pos.nodeBefore, $pos.nodeAfter]) {
      const mark = node && type.isInSet(node.marks);
      if (!mark || mark.attrs.author !== who.author) continue;
      const ago = Date.parse(who.at) - Date.parse(mark.attrs.at);
      if (ago >= 0 && ago < ONE_CHANGE_MS) return mark;
    }
  }
  return type.create(who);
}

/** Takes out `inlines` of `tr` as a tracked change. */
function takeOut(tr, inlines, who) {
  for (const { node, from, to } of [...inlines].reverse()) {
    if (isDeleted(node)) continue;
    const mark = inserted.isInSet(node.marks);
    if (mark && mark.attrs.author === who.author) {
      tr.delete(from, to);
    } else {
      tr.addMark(from, to, changeAt(deleted, tr.doc, who, from, to));
    }
  }
}

const inText = (doc, { from, to }) => doc.resolve(from).parent.inlineContent && doc.resolve(to).parent.inlineContent;

const holdsBlocks = (slice) => slice.size > 0 && Boolean(slice.content.firstChild?.isBlock);

/** Whether `tr` moves or remakes blocks (a paragraph into a list): one that
 * a step takes out is there at the end as well. */
function movesBlocks(tr) {
  const taken = new Set();
  tr.steps.forEach((step, i) => {
    const doc = tr.docs[i];
    if (!(step instanceof ReplaceStep) || step.from === step.to || inText(doc, step)) return;
    doc.nodesBetween(step.from, step.to, (node, pos) => {
      if (node.attrs.id && pos >= step.from && pos + node.nodeSize <= step.to) taken.add(node.attrs.id);
      return node.type === schema.nodes.section;
    });
  });
  if (!taken.size) return false;
  let any = false;
  tr.doc.descendants((node) => {
    any = any || taken.has(node.attrs.id);
    return !any && node.type === schema.nodes.section;
  });
  return any;
}

/** Whether `content` is only the empty line that a section, or a report,
 * can't be without. */
function isFiller(content) {
  const only = content.childCount === 1 && content.firstChild;
  if (only?.type === schema.nodes.section) return isFiller(only.content);
  return Boolean(only?.isTextblock) && !only.content.size;
}

/** `tr` as a new transaction from `state` with its steps run through
 * `each(out, step, kept)`, which makes one in `out`. */
function remake(tr, state, each) {
  const out = state.tr;
  const kept = new Kept();
  tr.steps.forEach((step) => {
    const here = step.map(kept);
    if (here) each(out, here, kept, step);
  });
  out.setSelection(placed(tr, out.doc, kept, state.selection));
  Object.assign(out.meta, tr.meta);
  if (tr.storedMarksSet) out.setStoredMarks(tr.storedMarks);
  if (tr.scrolledIntoView) out.scrollIntoView();
  return out;
}

/** The selection of `tr` in `doc`, which has `kept` in it as well. */
function placed(tr, doc, kept, before) {
  const sel = tr.selection;
  // After the Delete key the cursor is past what it took out; after
  // Backspace, or with a selection, before that.
  const [first] = tr.steps;
  const forward = before.empty && first instanceof ReplaceStep && first.from === before.head;
  const side = forward ? 1 : -1;
  if (sel instanceof TextSelection) return TextSelection.between(doc.resolve(kept.map(sel.anchor, side)), doc.resolve(kept.map(sel.head, side)));
  const at = kept.map(sel.from, 1);
  if (sel instanceof NodeSelection && doc.nodeAt(at)?.type === sel.node.type) return NodeSelection.create(doc, at);
  return Selection.near(doc.resolve(Math.min(at, doc.content.size)));
}

/** Takes out what is from `from` to `to` in `tr` as a tracked change;
 * answers how much of it stays. */
function takeAway(tr, from, to, who) {
  const size = tr.doc.content.size;
  const mark = tr.steps.length;
  const ends = endsIn(tr.doc, from, to);
  takeOut(tr, inlinesIn(tr.doc, from, to), who);
  takeEnds(tr, ends, mark, who, from, to - from);
  return to - from - size + tr.doc.content.size;
}

/** The edit's `here` as a tracked change in `out`: what it takes out, then
 * what it puts in after that. Answers how much more is there than the edit
 * would have left. */
function replaceTracked(out, here, who) {
  const text = inText(out.doc, here);
  const stays = here.from === here.to ? 0 : takeAway(out, here.from, here.to, who);
  const { slice } = here;
  if (!slice.size) return stays;
  if (stays && !text && isFiller(slice.content)) return stays - slice.size;
  const at = here.from + stays;
  const ends = text && endsOf(out.doc.resolve(at).parent);
  // Blocks put in keep what was deleted in them already.
  const mark = text ? changeAt(inserted, out.doc, who, at) : inserted.create(who);
  out.step(new ReplaceStep(at, at, markedSlice(slice, mark, text ? undefined : isDeleted)));
  if (!text) putBlocks(out, at, at + slice.size, who);
  else if (holdsBlocks(slice)) settleEnds(out, at, slice.size, ends, who);
  return stays;
}

/** `tr`, an edit of `state`, as tracked changes made by `who`,
 * `{ author, at }`. A section taken out stays, with all that is in it taken
 * out. Not tracked: blocks moved, a paragraph made a list or a list a
 * paragraph, and the settings of tables, charts and pictures. */
export function tracked(tr, state, who) {
  const moves = movesBlocks(tr);
  return remake(tr, state, (out, here, kept, step) => {
    const before = out.doc;
    const whole = here instanceof ReplaceStep && !inText(before, here);
    if (here instanceof ReplaceStep && !(whole && moves)) {
      kept.follow(step, step.from, replaceTracked(out, here, who));
      return;
    }
    out.step(here);
    kept.follow(step);
    if (here instanceof AddMarkStep || here instanceof RemoveMarkStep) trackWordLooks(out, before, here.from, here.to, who);
    else trackBlockLook(out, before, here, who);
  });
}

/** Whether `content` has words with changes of their own. */
function hasChanges(content) {
  let any = false;
  content.descendants((node) => {
    any = any || node.marks.some((mark) => CHANGES.includes(mark.type));
    return !any;
  });
  return any;
}

/** Whether `step` puts in or joins ends of texts of which one has changes. */
function touchesEnds(doc, step) {
  const [first, last] = [step.from, step.to].map((pos) => doc.resolve(pos).parent);
  return (first !== last || holdsBlocks(step.slice)) && [first, last].some((node) => node.attrs.track);
}

/** `tr`, not tracked, with what it puts in free of the tracked changes
 * around it: words typed inside a deleted sentence are not deleted, and of
 * a paragraph split or joined each end keeps its own. */
export function untracked(tr, state) {
  const mends = (doc, step) => step instanceof ReplaceStep && inText(doc, step) && (hasChanges(step.slice.content) || touchesEnds(doc, step));
  if (!tr.steps.some((step, i) => mends(tr.docs[i], step))) return tr;
  return remake(tr, state, (out, here) => {
    if (!mends(out.doc, here)) {
      out.step(here);
      return;
    }
    const { slice } = here;
    const ends = touchesEnds(out.doc, here) && endsOf(out.doc.resolve(here.to).parent);
    out.step(new ReplaceStep(here.from, here.to, markedSlice(slice, null)));
    if (ends) settleEnds(out, here.from, slice.size, ends, null);
  });
}
