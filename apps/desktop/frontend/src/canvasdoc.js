// Free-layout pages in the editor's document (Phase 14): the changes to a
// section's frames as transactions, and the plugin that keeps the frames and
// the section's blocks in step. No page and no mouse here (`canvasedit.js`),
// and the sums are `canvasmodel.js`'s.
//
// A section's `canvas` attribute is what Rust holds. The section's blocks are
// its reading order; the plugin puts every block that is new in a frame, so
// Enter, Backspace, a paste or undo in a frame's text need nothing of their
// own.
import { Plugin, PluginKey } from 'prosemirror-state';
import { randomHex } from './dom.js';
import { chainOf, evenChain, fitBlocks, headOf, moveInReading, newFrame, readingOrder, withoutFrame } from './canvasmodel.js';
import { newBlockId, newSectionId } from './ast.js';
import { schema } from './schema.js';

const newFrameId = () => `f${randomHex(12)}`;

/** Blocks that belong to flowing pages (`fits_in_frame` in canvas.rs). */
const UNFIT = new Set(['contents', 'index', 'bibliography', 'page_break', 'column_break']);

const idsOf = (section) => {
  const ids = [];
  section.forEach((b) => ids.push(b.attrs.id));
  return ids;
};

/** Every free-layout section of `doc`: `{ id, node, pos, canvas, ids }`. */
export function canvasSections(doc) {
  const out = [];
  doc.forEach((node, pos) => {
    if (node.attrs.canvas) out.push({ id: node.attrs.id, node, pos, canvas: node.attrs.canvas, ids: idsOf(node) });
  });
  return out;
}

export const canvasSection = (doc, id) => canvasSections(doc).find((s) => s.id === id) || null;

/** The frame that shows block `id`: `{ section, page, frame }`, or null. */
export function frameOfBlock(doc, id) {
  for (const section of canvasSections(doc)) {
    for (const [page, { frames }] of section.canvas.pages.entries()) {
      const frame = frames.find((f) => f.content.type === 'blocks' && f.content.blocks.includes(id));
      if (frame) return { section, page, frame };
    }
  }
  return null;
}

/** The blocks that `frame` names in `section`, in order: `{ node, pos }`. A
 * linked frame names none; its text is that of the first of its chain. */
export function blocksOf(section, frame) {
  const out = [];
  if (frame.content.type !== 'blocks') return out;
  section.node.forEach((node, offset) => {
    if (frame.content.blocks.includes(node.attrs.id)) out.push({ node, pos: section.pos + 1 + offset });
  });
  return out;
}

/** What a frame holds, for its icon and what a click does: a shape's name,
 * 'image', 'chart', 'table' or 'equation' when that is all, else 'text'. */
export function kindOf(section, frame) {
  if (frame.content.type === 'shape') return frame.content.shape;
  if (chainOf(section.canvas, frame).length > 1) return 'text';
  const [first, ...rest] = blocksOf(section, frame);
  const alone = rest.length === 0 && first && { image: 'image', chart_ref: 'chart', table_ref: 'table', equation: 'equation' }[first.node.type.name];
  return alone || 'text';
}

// ---------------------------------------------------------------- the plugin

const key = new PluginKey('canvas');

/** `waits(node)`: an empty line that only the editor has, which no frame
 * shows. `refuse(message)` tells why an edit was not made. */
export function canvasPlugin({ waits, refuse }) {
  return new Plugin({
    key,
    filterTransaction(tr, state) {
      if (!tr.docChanged || tr.getMeta('remote')) return true;
      const unfit = ({ node }) => {
        let n = 0;
        node.forEach((b) => (n += UNFIT.has(b.type.name)));
        return n;
      };
      const before = new Map(canvasSections(state.doc).map((s) => [s.id, unfit(s)]));
      const ok = canvasSections(tr.doc).every((s) => unfit(s) <= (before.get(s.id) || 0));
      if (!ok) refuse('A free-layout page can’t hold a page break, contents list, index or reference list. Put it on an ordinary page.');
      return ok;
    },
    appendTransaction(trs, _old, state) {
      if (!trs.some((t) => t.docChanged)) return null;
      let tr = null;
      for (const s of canvasSections(state.doc)) {
        const nodes = new Map();
        s.node.forEach((b) => nodes.set(b.attrs.id, b));
        const spare = (blocks) => newFrame('text', newFrameId(), { x: 200, y: 200, w: 1000, h: 600 }, blocks);
        const canvas = fitBlocks(s.canvas, s.ids, { waits: (id) => waits(nodes.get(id)), spare });
        if (canvas !== s.canvas) tr = (tr || state.tr).setNodeAttribute(s.pos, 'canvas', canvas);
      }
      return tr;
    },
  });
}

/** Whether the cursor is at the very start (`back`) or end of a frame's
 * text, where Backspace or Delete would join it with another frame's. */
export function atFrameEdge(state, back) {
  const { empty, $head } = state.selection;
  if (!empty || $head.depth < 2 || !$head.node(1).attrs.canvas) return false;
  if ($head.parentOffset !== (back ? 0 : $head.parent.content.size)) return false;
  // In a list Backspace first moves the item out, as elsewhere.
  if (back && $head.depth > 2) return false;
  for (let d = 2; d < $head.depth; d += 1) if ($head.index(d) !== $head.node(d).childCount - 1) return false;
  const id = $head.node(2).attrs.id;
  const found = frameOfBlock(state.doc, id);
  return Boolean(found) && found.frame.content.blocks.at(back ? 0 : -1) === id;
}

// ---------------------------------------------------------------- pages

const setCanvas = (tr, section, canvas, label) => tr.setNodeAttribute(section.pos, 'canvas', canvas).setMeta('label', label);

const setFrames = (canvas, page, frames) => ({ ...canvas, pages: canvas.pages.map((p, i) => (i === page ? { ...p, frames } : p)) });

/** A new section with one empty free-layout page, at document position
 * `pos` (between two sections). `line` is the section's empty line, which a
 * section can't be without: `{ tr, section }`. */
export function addSection(state, pos, master, line) {
  const id = newSectionId();
  const node = schema.nodes.section.create({ id, master_page: master, canvas: { pages: [{ frames: [] }] } }, [line]);
  return { tr: state.tr.insert(pos, node).setMeta('label', 'Add free-layout page'), section: id };
}

/** One more empty page after page `page` of `section`. */
export function addPage(state, section, page) {
  const pages = [...section.canvas.pages];
  pages.splice(page + 1, 0, { frames: [] });
  return setCanvas(state.tr, section, { ...section.canvas, pages }, 'Add free-layout page');
}

/** Takes page `page` of `section` out with all that is on it; the section
 * goes with its last page. Null when it is all the report has. */
export function removePage(state, section, page, line) {
  const { tr, doc } = state;
  if (section.canvas.pages.length === 1) {
    if (doc.childCount === 1) return null;
    return tr.delete(section.pos, section.pos + section.node.nodeSize).setMeta('label', 'Delete free-layout page');
  }
  const { frames } = section.canvas.pages[page];
  const canvas = frames.reduce((c, f) => withoutFrame(c, f.id), section.canvas);
  // Text that runs on to another page stays there.
  const kept = new Set(readingOrder(canvas, section.ids).flatMap((o) => o.frame.content.blocks));
  const gone = frames.flatMap((f) => blocksOf(section, f)).filter(({ node }) => !kept.has(node.attrs.id));
  setCanvas(tr, section, { ...canvas, pages: canvas.pages.filter((_, i) => i !== page) }, 'Delete free-layout page');
  return takeOut(tr, section, gone, line);
}

/** Takes `gone` (`blocksOf`) out of `section`; `line` stands in when that
 * leaves the section with no blocks. */
function takeOut(tr, section, gone, line) {
  if (gone.length && gone.length === section.node.childCount) tr.insert(section.pos + section.node.nodeSize - 1, line);
  for (const { node, pos } of [...gone].sort((a, b) => b.pos - a.pos)) tr.delete(pos, pos + node.nodeSize);
  return tr;
}

// ---------------------------------------------------------------- frames

/** Puts a new frame of `kind` at `rect` on page `page` of `section`, in
 * front of the others and read after them; `node` is the block it shows
 * (none: a shape). The section's empty line (`waits`) goes once there is a
 * real block. Answers `{ tr, frame, block }`. */
export function addFrame(state, section, page, kind, rect, node, waits) {
  const { tr } = state;
  const id = newFrameId();
  const block = node && newBlockId();
  const frame = newFrame(kind, id, rect, block ? [block] : []);
  const label = `Add ${kind === 'text' ? 'text frame' : kind.replace('_', ' ')}`;
  setCanvas(tr, section, setFrames(section.canvas, page, [...section.canvas.pages[page].frames, frame]), label);
  if (!node) return { tr, frame: id, block: null };
  // Read after what is on this page and the pages before it.
  const earlier = readingOrder({ pages: section.canvas.pages.slice(0, page + 1) }, section.ids);
  const last = Math.max(-1, ...earlier.flatMap((o) => o.frame.content.blocks.map((b) => section.ids.indexOf(b))));
  let at = section.pos + 1;
  for (let i = 0; i <= last; i += 1) at += section.node.child(i).nodeSize;
  tr.insert(at, node.type.create({ ...node.attrs, id: block }, node.content, node.marks));
  const blank = section.node.childCount === 1 && waits(section.node.firstChild) && section.node.firstChild;
  if (blank) {
    const from = tr.mapping.map(section.pos + 1, 1);
    if (tr.doc.nodeAt(from) === blank) tr.delete(from, from + blank.nodeSize);
  }
  return { tr, frame: id, block };
}

/** Changes frame `id` of `section`: `change(frame)` gives the new one. Null
 * when it is as before. The frames it is linked with stay as wide as it. */
export function changeFrame(state, section, id, change, label) {
  let changed = false;
  let widened = false;
  const pages = section.canvas.pages.map((p) => ({
    ...p,
    frames: p.frames.map((f) => {
      if (f.id !== id) return f;
      const next = tidy(change(f));
      changed = JSON.stringify(next) !== JSON.stringify(tidy(f));
      widened = isWider(f, next);
      return next;
    }),
  }));
  if (!changed) return null;
  const canvas = { ...section.canvas, pages };
  return setCanvas(state.tr, section, widened ? evenChain(canvas, id) : canvas, label);
}

/** Whether the text of `next` has another width than that of `frame`. */
export const isWider = (frame, next) => frame.rect.w !== next.rect.w || (frame.inset || 0) !== (next.inset || 0);

/** A frame as Rust writes it: what is not set is left out. */
function tidy({ id, rect, locked, fill, line, inset, content }) {
  return { id, rect, ...(locked ? { locked } : {}), ...(fill ? { fill } : {}), ...(line ? { line } : {}), ...(inset ? { inset } : {}), content };
}

/** The section's blocks in the order `order` (ids), as a step of `tr`; those
 * not named go. */
function setOrder(tr, { ids, node, pos }, order) {
  const blocks = new Map(ids.map((b, i) => [b, node.child(i)]));
  return tr.replaceWith(pos + 1, pos + node.nodeSize - 1, order.map((b) => blocks.get(b)));
}

/** `canvas` with what the frames of `contents` (ids) show replaced. */
const withContents = (canvas, contents) => ({
  ...canvas,
  pages: canvas.pages.map((p) => ({ ...p, frames: p.frames.map((f) => (contents.has(f.id) ? { ...f, content: contents.get(f.id) } : f)) })),
});

/** Why the text of `chain` (`chainOf`) can't run on to page `page`, or to
 * `frame` there; null when it can. As `check_links` in canvas.rs, and what
 * would surprise. */
export function linkProblem(section, chain, page, frame = null) {
  if (chain.some((c) => c.frame.id === frame?.id)) return 'The text runs through that frame already.';
  if (frame?.content.type === 'linked') return 'That frame shows text that comes from another frame. Unlink it first.';
  if (frame && kindOf(section, frame) !== 'text') return 'Text can only go on in a text frame.';
  if (frame?.locked) return 'That frame is locked. Unlock it on the Frame tab first.';
  if (page < chain.at(-1).page) return 'Text goes on in a frame on the same page or a later one, not on a page before it.';
  return null;
}

/** Lets the text that frame `from` is in run on, after the last frame it has,
 * to frame `to`. What `to` held comes after it; an empty line on either side
 * goes. */
export function linkFrames(state, section, from, to) {
  const { canvas } = section;
  const all = canvas.pages.flatMap((p) => p.frames);
  const [source, target] = [from, to].map((id) => all.find((f) => f.id === id));
  const { head } = headOf(canvas, source);
  const last = chainOf(canvas, source).at(-1).frame;
  const named = (frame) => {
    const own = blocksOf(section, frame);
    const blank = own.length === 1 && own[0].node.type === schema.nodes.paragraph && own[0].node.content.size === 0;
    return { ids: own.map(({ node }) => node.attrs.id), blank };
  };
  const [mine, theirs] = [named(head), named(target)];
  const blocks = [...(mine.blank && !theirs.blank ? [] : mine.ids), ...(theirs.blank ? [] : theirs.ids)];
  const moved = new Set([...mine.ids, ...theirs.ids]);
  const order = section.ids.flatMap((id) => (id === mine.ids[0] ? blocks : moved.has(id) ? [] : [id]));
  const next = withContents(canvas, new Map([[head.id, { type: 'blocks', blocks }], [to, { type: 'linked', from: last.id }]]));
  const tr = setCanvas(state.tr, section, evenChain(next, last.id), 'Link frames');
  return order.length === section.ids.length && order.every((id, i) => id === section.ids[i]) ? tr : setOrder(tr, section, order);
}

/** A new frame on page `page` that the text of frame `from` runs on to, at
 * `rect` but as wide as the others: `{ tr, frame }`. */
export function addLinked(state, section, page, from, rect) {
  const { canvas } = section;
  const source = canvas.pages.flatMap((p) => p.frames).find((f) => f.id === from);
  const last = chainOf(canvas, source).at(-1).frame;
  const id = newFrameId();
  const frame = { id, rect, content: { type: 'linked', from: last.id } };
  const next = setFrames(canvas, page, [...canvas.pages[page].frames, frame]);
  return { tr: setCanvas(state.tr, section, evenChain(next, last.id), 'Add linked frame'), frame: id };
}

/** Ends the text of a chain before frame `id`, or after it when it is the
 * first: all the text stays in the frames before, and those after go on
 * with an empty line of their own. Null when it is not linked. */
export function unlinkFrame(state, section, id) {
  const { canvas } = section;
  const frame = canvas.pages.flatMap((p) => p.frames).find((f) => f.id === id);
  const chain = chainOf(canvas, frame);
  if (chain.length === 1) return null;
  const cut = chain[Math.max(chain.findIndex((c) => c.frame.id === id), 1)].frame;
  const block = newBlockId();
  const last = blocksOf(section, chain[0].frame).at(-1);
  const tr = setCanvas(state.tr, section, withContents(canvas, new Map([[cut.id, { type: 'blocks', blocks: [block] }]])), 'Unlink frame');
  return tr.insert(last.pos + last.node.nodeSize, schema.nodes.paragraph.create({ id: block }));
}

/** Puts `frames` in place of those of page `page` (their layers). */
export const setLayers = (state, section, page, frames) => setCanvas(state.tr, section, setFrames(section.canvas, page, frames), 'Change layers');

/** Takes frame `id` out with what it holds. A frame of blocks goes once its
 * blocks have: with changes tracked they stay, struck out, and so does it. */
export function removeFrame(state, section, id, line) {
  const page = section.canvas.pages.findIndex((p) => p.frames.some((f) => f.id === id));
  if (page < 0) return null;
  const { frames } = section.canvas.pages[page];
  const frame = frames.find((f) => f.id === id);
  // Text that runs through other frames too stays in those.
  const runsOn = section.canvas.pages.some((p) => p.frames.some((f) => f.content.type === 'linked' && f.content.from === id));
  if (frame.content.type !== 'blocks' || runsOn) return setCanvas(state.tr, section, withoutFrame(section.canvas, id), 'Delete frame');
  return takeOut(state.tr, section, blocksOf(section, frame), line).setMeta('label', 'Delete frame');
}

/** Moves frame `id` `delta` places in the reading order; null when it can't. */
export function moveReading(state, section, id, delta) {
  const order = moveInReading(section.canvas, section.ids, id, delta);
  return order === section.ids ? null : setOrder(state.tr, section, order).setMeta('label', 'Change reading order');
}
