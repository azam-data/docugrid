// Track changes (Phase TC): turns an edit of the report's text into a
// tracked one. What is taken out stays, marked `deleted`; what is put in is
// marked `inserted`. One's own words that are still a tracked change just
// go. No page and no state of its own, so it is unit tested.
import { Fragment, Slice } from 'prosemirror-model';
import { NodeSelection, Selection, TextSelection } from 'prosemirror-state';
import { ReplaceStep } from 'prosemirror-transform';
import { schema } from './schema.js';

/** The author when the user has given no name (as `NO_NAME` in the app
 * core's `find_ops.rs`). */
export const NO_NAME = 'Author';

/** Letters typed one after the other are one change until this long after
 * its first. */
const ONE_CHANGE_MS = 10 * 60 * 1000;

const { inserted, deleted } = schema.marks;

export const isDeleted = (node) => Boolean(deleted.isInSet(node.marks));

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
      const plain = deleted.removeFromSet(inserted.removeFromSet(node.marks));
      out.push(node.mark(change ? change.addToSet(plain) : plain));
    }
  });
  return Fragment.from(out);
}

const markedSlice = (slice, ...how) => new Slice(marked(slice.content, ...how), slice.openStart, slice.openEnd);

/** A slice to copy: what is deleted stays behind. */
export function withoutDeleted(slice) {
  const live = (content) => {
    const out = [];
    content.forEach((node) => {
      if (!node.isInline) out.push(node.copy(live(node.content)));
      else if (!isDeleted(node)) out.push(node);
    });
    return Fragment.from(out);
  };
  return new Slice(live(slice.content), slice.openStart, slice.openEnd);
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

/** Takes out `inlines` of `tr` as a tracked change; answers how much of
 * them is gone. */
function takeOut(tr, inlines, who) {
  let gone = 0;
  for (const { node, from, to } of [...inlines].reverse()) {
    if (isDeleted(node)) continue;
    const mark = inserted.isInSet(node.marks);
    if (mark && mark.attrs.author === who.author) {
      tr.delete(from, to);
      gone += to - from;
    } else {
      tr.addMark(from, to, changeAt(deleted, tr.doc, who, from, to));
    }
  }
  return gone;
}

const hasText = (content) => {
  let any = false;
  content.descendants((node) => {
    any = any || node.isInline;
    return !any;
  });
  return any;
};

const inText = (doc, { from, to }) => doc.resolve(from).parent.inlineContent && doc.resolve(to).parent.inlineContent;

/** Whether `step` takes blocks with text out between other blocks, as
 * moving or remaking them does. */
const takesBlocks = (doc, step) => step instanceof ReplaceStep && step.to > step.from && !inText(doc, step) && inlinesIn(doc, step.from, step.to).length > 0;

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

/** `tr`, an edit of `state`, with its changes to the text tracked as made
 * by `who`, `{ author, at }`. Formatting, paragraphs split and joined, and
 * whole blocks are changed as they are (Phase TC, session 3). */
export function tracked(tr, state, who) {
  const moves = tr.steps.some((step, i) => takesBlocks(tr.docs[i], step));
  return remake(tr, state, (out, here, kept, step) => {
    const text = here instanceof ReplaceStep && inText(out.doc, here);
    const puts = here instanceof ReplaceStep && hasText(here.slice.content);
    const inlines = text ? inlinesIn(out.doc, here.from, here.to) : [];
    if (!inlines.length) {
      if (!puts || (!text && moves)) out.step(here);
      else {
        // Blocks put in keep the changes that they came with.
        const mark = text ? changeAt(inserted, out.doc, who, here.from) : inserted.create(who);
        const keep = text ? undefined : (node) => isDeleted(node);
        out.step(new ReplaceStep(here.from, here.to, markedSlice(here.slice, mark, keep)));
      }
      kept.follow(step);
      return;
    }
    const stays = here.to - here.from - takeOut(out, inlines, who);
    const at = here.from + stays;
    if (puts) out.step(new ReplaceStep(at, at, markedSlice(here.slice, changeAt(inserted, out.doc, who, at))));
    kept.follow(step, step.from, stays);
  });
}

/** `tr` with the text it puts in free of the tracked changes around it:
 * words typed inside a deleted sentence are not deleted. */
export function untracked(tr, state) {
  const dirty = (content) => {
    let any = false;
    content.descendants((node) => {
      any = any || Boolean(isDeleted(node) || inserted.isInSet(node.marks));
      return !any;
    });
    return any;
  };
  const typed = (step, i) => step instanceof ReplaceStep && dirty(step.slice.content) && inText(tr.docs[i], step);
  if (!tr.steps.some(typed)) return tr;
  return remake(tr, state, (out, here) => {
    const put = here instanceof ReplaceStep && dirty(here.slice.content) && inText(out.doc, here);
    out.step(put ? new ReplaceStep(here.from, here.to, markedSlice(here.slice, null)) : here);
  });
}
