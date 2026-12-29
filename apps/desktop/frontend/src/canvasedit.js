// Free-layout pages on the screen (Phase 14): frames are drawn, selected,
// moved and resized on the real pages of the page editor, with guides where
// they line up; a click inside a text frame puts the caret there and typing
// goes on as on any page. The sums are `canvasmodel.js`'s, the changes to
// the document `canvasdoc.js`'s; the Frame tab and the lists of frames
// (`frametab.js`, `framelists.js`) work through `frames` below.
import { Selection } from 'prosemirror-state';
import { $, h, toast } from './dom.js';
import { emit, on, store } from './store.js';
import { editorCommands, editorView, emptyLines, sectionHere, setFrameInserter } from './editor.js';
import { editorMode, focusDocument, pagesCanvas, pagesFinal, pagesView, setCanvasHost } from './pageedit.js';
import { isTypingKey } from './pagemath.js';
import { addFrame, addPage, addSection, blocksOf, canvasSection, canvasSections, changeFrame, frameOfBlock, kindOf, moveReading, removeFrame, removePage, setLayers } from './canvasdoc.js';
import { drawnRect, frameAt, headOf, moveLayer, nudge, snapMove, snapResize, usualRect } from './canvasmodel.js';
import { trackingBy } from './tracking.js';
import { schema } from './schema.js';
import { lengthText } from './unitsmodel.js';
import { windowUnit } from './units.js';

/** Tenths of a millimetre in a point. */
const TENTHS = 254 / 72;
/** How far the mouse goes before a press is a drag (CSS pixels). */
const DRAG_FROM = 3;
/** How near a frame's border a click is on the border (CSS pixels). */
const EDGE = 5;
/** Room under a picture or chart for its caption's line: 6 mm. */
const CAPTION = 60;

const ui = {
  /** The free-layout page in use, `{ section, page }` (the section's id and
   * the page's place in it), or null on ordinary pages. */
  at: null,
  /** The frame in use there, and whether the caret is in its text. */
  frame: null,
  typing: false,
  /** What the next drag draws (`KINDS`), or null. */
  tool: null,
  /** The rectangle drawn for a picture or chart that is still being
   * chosen. */
  room: null,
  /** `{ kind: 'draw' | 'move' | 'resize', from, start, rect, guides, on }`. */
  drag: null,
  /** The frame to fit to its content once it is laid out, `{ id, step }`. */
  fit: null,
  /** Bring the page in use on screen once it is laid out. */
  reveal: false,
};

const doc = () => editorView()?.state.doc;
const pt = (tenths) => tenths / TENTHS;
/** CSS pixels for a length in tenths of a mm, and back. */
const px = (tenths) => pt(tenths) * pagesCanvas.scale();
const fromPx = (pixels) => (pixels / pagesCanvas.scale()) * TENTHS;

// ---------------------------------------------------------------- where things are

/** The free-layout page that page `index` of the report is, or null. */
function pageAt(index) {
  if (!doc()) return null;
  for (const section of canvasSections(doc())) {
    const start = pagesCanvas.start(section.id);
    if (start >= 0 && index >= start && index < start + section.canvas.pages.length) return { section, page: index - start, index };
  }
  return null;
}

/** The page in use as it is now: `{ section, page, index, frames, frame }`;
 * `index` is -1 until a new section is laid out. */
function current() {
  const section = ui.at && doc() && canvasSection(doc(), ui.at.section);
  if (!section || !section.canvas.pages[ui.at.page]) return null;
  const { frames } = section.canvas.pages[ui.at.page];
  const start = pagesCanvas.start(section.id);
  return { section, page: ui.at.page, index: start < 0 ? -1 : start + ui.at.page, frames, frame: frames.find((f) => f.id === ui.frame) || null };
}

/** What frames snap to on the page in use, but for `frame` itself. */
function snapping(now, frame, e) {
  const p = pagesCanvas.pages()[now.index];
  const m = store.state?.page_looks?.[now.section.node.attrs.master_page]?.margins;
  return {
    page: { w: Math.round(p.w * TENTHS), h: Math.round(p.h * TENTHS) },
    others: now.frames.filter((f) => f !== frame).map((f) => f.rect),
    margins: m ? { left: m.left * 10, right: m.right * 10, top: m.top * 10, bottom: m.bottom * 10 } : null,
    free: e.altKey,
    keepRatio: e.shiftKey,
  };
}

/** The mouse on page `index`, in tenths of a mm from its corner. */
function mouseOn(index, e) {
  const box = pagesCanvas.pages()[index].el.getBoundingClientRect();
  return { x: fromPx(e.clientX - box.left), y: fromPx(e.clientY - box.top) };
}

// ---------------------------------------------------------------- what is in use

function changed() {
  draw();
  emit('frame-changed');
  emit('selection-changed');
}

/** Takes page `at` (`pageAt`'s, or null) and frame `id` on it into use. */
function use(at, id = null, typing = false) {
  ui.at = at && { section: at.section.id, page: at.page };
  ui.frame = id;
  ui.typing = typing;
  if (at && !typing) cursorToSection(at.section, id);
  changed();
}

/** The classic editor's cursor goes along, so Page setup and the like act
 * on the free-layout section. */
function cursorToSection(section, id) {
  const { state } = editorView();
  if (state.selection.$from.depth && state.selection.$from.node(1) === section.node && !id) return;
  const frame = id && section.canvas.pages.flatMap((p) => p.frames).find((f) => f.id === id);
  const pos = (frame && blocksOf(section, frame)[0]?.pos) ?? section.pos + 1;
  editorView().dispatch(state.tr.setSelection(Selection.near(state.doc.resolve(pos))));
}

/** The caret was drawn: in a frame's text, that frame is in use. */
function followCaret() {
  const block = pagesCanvas.caretBlock();
  const found = block && doc() && frameOfBlock(doc(), block);
  if (!found) {
    if (ui.at) use(null);
    return;
  }
  const { section, page, frame } = found;
  if (ui.typing && ui.frame === frame.id && ui.at?.page === page && ui.at.section === section.id) return;
  use({ section, page }, frame.id, true);
}

/** After the report changed: lets go of what is no longer there. */
function check() {
  if (!ui.at) return;
  const now = current();
  if (!now) use(null);
  else if (ui.frame && !now.frame) use(now);
  else {
    draw();
    emit('frame-changed');
  }
}

// ---------------------------------------------------------------- drawing over the page

/** The handles of a frame: a line's ends, or its corners and sides. */
function handlesOf(frame) {
  if (frame.content.shape !== 'line') return ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'];
  if (!frame.rect.h) return ['w', 'e'];
  return frame.rect.w ? ['nw', 'se'] : ['n', 's'];
}

const place = ({ x, y, w, h: height }) => ({ left: `${px(x)}px`, top: `${px(y)}px`, width: `${px(w)}px`, height: `${px(height)}px` });

function draw() {
  for (const el of document.querySelectorAll('#live-pages .frame-layer')) el.remove();
  const now = current();
  const page = now && now.index >= 0 && pagesCanvas.pages()[now.index];
  if (!page || editorMode() !== 'pages' || pagesFinal.on()) return;
  const { drag } = ui;
  const outlines = now.frames.map((f) => {
    const mine = f === now.frame;
    const rect = mine && drag?.on ? drag.rect : f.rect;
    const handles = mine && !f.locked ? handlesOf(f) : [];
    return h(
      'div',
      { class: `frame-box${mine ? ' in-use' : ''}${f.locked ? ' locked' : ''}`, 'data-frame': f.id, style: place(rect) },
      handles.map((handle) => h('div', { class: `frame-handle at-${handle}`, 'data-handle': handle, 'aria-hidden': 'true' })),
    );
  });
  const drawn = drag?.on && drag.kind === 'draw' ? h('div', { class: 'frame-box in-use', style: place(drag.rect) }) : null;
  const guides = (drag?.on && drag.guides) || [];
  const lines = guides.map((g) => h('div', { class: `frame-guide ${g.axis === 'x' ? 'down' : 'across'}`, style: { [g.axis === 'x' ? 'left' : 'top']: `${px(g.at)}px` } }));
  page.el.append(h('div', { class: 'frame-layer' }, outlines, drawn, lines, drag?.on ? sizeNote(drag) : null));
}

/** The place or size beside a frame being dragged. */
function sizeNote({ kind, rect }) {
  const [a, b, sign] = kind === 'move' ? [rect.x, rect.y, ', '] : [rect.w, rect.h, ' × '];
  const unit = windowUnit();
  return h('div', { class: 'frame-size', style: { left: `${px(rect.x + rect.w / 2)}px`, top: `${px(rect.y + rect.h)}px` } }, `${lengthText(a / 10, unit)}${sign}${lengthText(b / 10, unit)}`);
}

// ---------------------------------------------------------------- the mouse

/** `setCanvasHost`'s press: what a press at `point` on the pages does. */
function press(e, point) {
  const at = pageAt(point.page);
  ui.room = null;
  if (!at) {
    if (ui.tool) {
      toast('Frames are drawn on a free-layout page: Insert › Free-layout page.');
      setTool(null);
    }
    if (ui.at) use(null);
    return null;
  }
  const from = { x: point.x * TENTHS, y: point.y * TENTHS };
  if (ui.tool) {
    use(at);
    ui.drag = { kind: 'draw', tool: ui.tool, from, x: e.clientX, y: e.clientY, on: false };
    return true;
  }
  const handle = e.target.closest?.('.frame-handle');
  if (handle && current()?.frame) {
    const { id, rect } = current().frame;
    use(at, id);
    ui.drag = { kind: 'resize', handle: handle.dataset.handle, from, start: rect, rect, x: e.clientX, y: e.clientY, on: false };
    return true;
  }
  const hit = frameAt(at.section.canvas.pages[at.page].frames, from, fromPx(EDGE));
  if (!hit) {
    use(at);
    return true;
  }
  const { frame, part } = hit;
  const kind = kindOf(at.section, frame);
  // Text, cells and equations take the click themselves.
  if (part === 'inside' && ['text', 'table', 'equation'].includes(kind)) {
    if (ui.frame !== frame.id) use(at, frame.id);
    return headOf(at.section.canvas, frame).head.content.blocks;
  }
  use(at, frame.id);
  if (!frame.locked) ui.drag = { kind: 'move', from, start: frame.rect, rect: frame.rect, x: e.clientX, y: e.clientY, on: false };
  return true;
}

function onMove(e) {
  const { drag } = ui;
  if (!drag) {
    showPointer(e);
    return;
  }
  if (!drag.on && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < DRAG_FROM) return;
  const now = current();
  if (!now) return;
  drag.on = true;
  const to = mouseOn(now.index, e);
  const [dx, dy] = [to.x - drag.from.x, to.y - drag.from.y];
  const options = snapping(now, now.frame, e);
  const { start } = drag;
  let next;
  if (drag.kind === 'draw') next = drawnRect(drag.from, to, options, drag.tool === 'line');
  else if (drag.kind === 'move') next = snapMove({ ...start, x: start.x + dx, y: start.y + dy }, options);
  else {
    const r = { ...start };
    if (drag.handle.includes('w')) [r.x, r.w] = [r.x + dx, r.w - dx];
    if (drag.handle.includes('e')) r.w += dx;
    if (drag.handle.includes('n')) [r.y, r.h] = [r.y + dy, r.h - dy];
    if (drag.handle.includes('s')) r.h += dy;
    // A picture's corners keep its shape; Shift lets go of it.
    const picture = kindOf(now.section, now.frame) === 'image' && drag.handle.length === 2;
    next = snapResize(r, drag.handle, { ...options, keepRatio: options.keepRatio !== picture, start });
  }
  drag.rect = next.rect;
  drag.guides = next.guides;
  draw();
}

function onUp() {
  const { drag } = ui;
  if (!drag) return;
  ui.drag = null;
  if (drag.kind === 'draw') {
    setTool(null);
    drawn(drag.tool, drag.on ? drag.rect : null, drag.from);
  } else if (drag.on) setRect(ui.frame, drag.rect, drag.kind === 'move' ? 'Move frame' : 'Resize frame');
  draw();
}

/** The pointer over a frame's border says that it can be moved. */
function showPointer(e) {
  const editor = $('page-editor');
  let over = false;
  if (editorMode() === 'pages' && !ui.tool && doc() && canvasSections(doc()).length) {
    const el = e.target.closest?.('.live-page');
    const at = el && pageAt(Number(el.dataset.page));
    const hit = at && frameAt(at.section.canvas.pages[at.page].frames, mouseOn(at.index, e), fromPx(EDGE));
    over = Boolean(hit) && (hit.part === 'edge' || ['image', 'chart'].includes(kindOf(at.section, hit.frame))) && !hit.frame.locked;
  }
  editor.classList.toggle('over-frame', over);
}

// ---------------------------------------------------------------- changes

/** Makes the change `build(state, section)` gives, as one undo step; those
 * with the same `step` one after another are one together. */
function alter(build, step = null) {
  pagesCanvas.change(() => make(build, step));
}

function make(build, step = null) {
  const view = editorView();
  const now = current();
  const tr = now && build(view.state, now.section, now);
  if (!tr) return false;
  if (step) tr.setMeta('coalesce', step);
  view.dispatch(tr);
  check();
  return true;
}

const setRect = (id, rect, label, step = null) => alter((state, section) => changeFrame(state, section, id, (f) => ({ ...f, rect }), label), step);

/** Puts a new frame of `kind` at `rect` on the page in use. */
function put(kind, rect, node = null) {
  const typing = kind === 'text';
  const edit = () =>
    make((state, section, now) => {
      const { tr, frame, block } = addFrame(state, section, now.page, kind, rect, node, emptyLines.is);
      ui.frame = frame;
      ui.typing = typing;
      if (!typing && node) {
        ui.fit = { id: frame, step: `add:${frame}` };
        tr.setMeta('coalesce', ui.fit.step);
      }
      tr.doc.descendants((n, pos) => {
        if (typing && n.attrs.id === block) tr.setSelection(Selection.near(tr.doc.resolve(pos + 1)));
        return n.type === schema.nodes.section;
      });
      return tr;
    });
  if (typing) pagesCanvas.write(edit);
  else pagesCanvas.change(edit);
}

/** Something was drawn with a tool: `rect`, or null for a click at `at`. */
function drawn(kind, rect, at) {
  const now = current();
  if (!now) return;
  if (kind === 'image' || kind === 'chart') {
    ui.room = rect || usualRect(kind, pageSize(now), { at });
    if (kind === 'image') editorCommands.image();
    else emit('new-chart');
    return;
  }
  put(kind, rect || usualRect(kind, pageSize(now), { at }), kind === 'text' ? schema.nodes.paragraph.create() : null);
}

const pageSize = (now) => {
  const p = pagesCanvas.pages()[now.index];
  return { w: Math.round(p.w * TENTHS), h: Math.round(p.h * TENTHS) };
};

/** `setFrameInserter`'s: a table, chart, picture or equation put in while a
 * free-layout page is in use gets a frame, in the room drawn for it or in
 * the middle of the page. */
function insertFramed(node, ratio) {
  const now = editorMode() === 'pages' && current();
  const kind = { table_ref: 'table', chart_ref: 'chart', image: 'image', equation: 'equation' }[node.type.name];
  if (!now || now.index < 0 || !kind) return false;
  const { room } = ui;
  ui.room = null;
  let rect = room || usualRect(kind, pageSize(now), { ratio });
  if (room && ratio) {
    const w = Math.round(Math.min(room.w, room.h * ratio));
    rect = { ...room, w, h: Math.round(w / ratio) };
  }
  // A picture fills its frame, so the frame's size is the picture's.
  put(kind, rect, kind === 'image' ? node.type.create({ ...node.attrs, width: 100 }) : node);
  return true;
}

/** How low what `frame` shows reaches, in tenths of a mm from the page's
 * top, as laid out; null when nothing of it is. */
function lowest(section, frame, boxes) {
  const mine = boxes.filter((b) => frame.content.blocks.includes(b.block));
  if (!mine.length) return null;
  const captioned = blocksOf(section, frame).at(-1)?.node.attrs.caption?.length;
  return Math.max(...mine.map((b) => b.bottom)) * TENTHS + (captioned ? CAPTION : 0) + (frame.inset || 0);
}

/** Makes frame `id` as tall as what it shows; false when that is not laid
 * out yet. */
async function fit(id, step = null) {
  const now = current();
  const frame = now?.frames.find((f) => f.id === id);
  if (!frame || frame.content.type !== 'blocks') return true;
  const bottom = lowest(now.section, frame, await pagesCanvas.boxes(frame.content.blocks));
  if (bottom === null) return false;
  // A little room under the last line's letters.
  const room = ['image', 'chart'].includes(kindOf(now.section, frame)) ? 0 : 10;
  const height = Math.max(Math.ceil(bottom - frame.rect.y) + room, 20);
  if (Math.abs(height - frame.rect.h) > 5) setRect(id, { ...frame.rect, h: height }, 'Fit frame to content', step);
  return true;
}

/** Moves the caret to the end of a text frame's text. */
function typeIn(now) {
  const { frame, index } = now;
  if (kindOf(now.section, frame) !== 'text') return;
  const { x, y, w, h: height } = frame.rect;
  pagesCanvas.caret({ page: index, x: pt(x + w), y: pt(y + height) }, frame.content.blocks);
}

function remove() {
  const now = current();
  if (!now?.frame) return;
  if (now.frame.locked) {
    toast('This frame is locked. Unlock it on the Frame tab first.');
    return;
  }
  const { id } = now.frame;
  pagesCanvas.letGo();
  use(now, id);
  alter((state, section) => removeFrame(state, section, id, emptyLines.make()));
}

function setTool(kind) {
  ui.tool = kind;
  $('page-editor').classList.toggle('drawing-frame', Boolean(kind));
  emit('frame-tool', kind);
}

// ---------------------------------------------------------------- the keyboard

/** `setCanvasHost`'s key: with a frame in use and no caret, the arrows move
 * it, Delete takes it out, Enter types in it, Tab goes to the next one and
 * Escape lets it go. From its text, Escape selects the frame itself. */
function key(e) {
  if (e.key === 'Escape' && (ui.tool || ui.drag)) {
    ui.drag = null;
    setTool(null);
    draw();
    return done(e);
  }
  const now = current();
  if (!now) return false;
  const plain = !e.ctrlKey && !e.metaKey && !e.altKey;
  if (ui.typing) {
    if (e.key !== 'Escape' || !plain) return false;
    pagesCanvas.letGo();
    use(now, now.frame?.id);
    return done(e);
  }
  const { frame } = now;
  const step = !e.altKey && !e.metaKey && nudge(e);
  if (step) {
    if (frame && !frame.locked) moveBy(frame.id, step);
    return done(e);
  }
  if (!plain) return false;
  if (e.key === 'Tab') {
    const i = now.frames.indexOf(frame);
    const next = e.shiftKey ? now.frames.at(i > 0 ? i - 1 : -1) : now.frames[(i + 1) % now.frames.length];
    if (next) use(now, next.id);
    return done(e);
  }
  if (e.key === 'Escape') use(now);
  else if (frame && (e.key === 'Delete' || e.key === 'Backspace')) remove();
  else if (frame && (e.key === 'Enter' || e.key === 'F2')) typeIn(now);
  else if (!isTypingKey(e)) return false;
  return done(e);
}

/** Moves by a key's `step` from where the frame is when the key's turn
 * comes: a held key's steps wait for one another. */
function moveBy(id, step) {
  const move = (f) => ({ ...f, rect: { ...f.rect, x: f.rect.x + step.x, y: f.rect.y + step.y } });
  alter((state, section) => changeFrame(state, section, id, move, 'Move frame'), `nudge:${id}`);
}

function done(e) {
  e.preventDefault();
  return true;
}

// ---------------------------------------------------------------- pages

/** A new free-layout page: after the one in use, or in a section of its own
 * `where` ('before' or 'after') the section with the cursor. */
function newPage(where) {
  const now = current();
  pagesCanvas.change(() => {
    const view = editorView();
    const { state } = view;
    if (where === 'next') {
      if (!now) return false;
      view.dispatch(addPage(state, now.section, now.page));
      ui.at = { section: now.section.id, page: now.page + 1 };
    } else {
      const here = now ? now.section.id : (pagesCanvas.caretSection() || sectionHere())?.id;
      let pos = where === 'before' ? 0 : state.doc.content.size;
      let master = 'report-body';
      state.doc.forEach((node, offset) => {
        if (node.attrs.id !== here) return;
        pos = where === 'before' ? offset : offset + node.nodeSize;
        master = node.attrs.master_page;
      });
      const { tr, section } = addSection(state, pos, master, emptyLines.make());
      view.dispatch(tr.setSelection(Selection.near(tr.doc.resolve(pos + 2))));
      ui.at = { section, page: 0 };
    }
    ui.frame = null;
    ui.typing = false;
    ui.reveal = true;
    pagesCanvas.letGo();
    changed();
    emit('open-tab', 'frame');
    return true;
  });
  focusDocument();
}

function deletePage() {
  const now = current();
  if (!now) return;
  if (trackingBy() && now.frames.some((f) => f.content.type === 'blocks')) {
    toast('Turn off Track changes to delete a free-layout page, or delete its frames one by one.');
    return;
  }
  pagesCanvas.letGo();
  alter((state, section) => {
    const tr = removePage(state, section, now.page, emptyLines.make());
    if (!tr) toast('This is the report’s only page. Add an ordinary section first (Insert › Section).');
    return tr;
  });
}

// ---------------------------------------------------------------- for the tab and the lists

const withFrame = (run) => {
  const now = current();
  if (now?.frame) run(now.frame, now);
};

export const frames = {
  /** `{ section, page, frames, frame, kind, typing }` of the free-layout
   * page in use (`kind` of the frame in use), or null. */
  now() {
    const now = editorMode() === 'pages' && !pagesFinal.on() && current();
    return now ? { ...now, kind: now.frame && kindOf(now.section, now.frame), typing: ui.typing } : null;
  },
  /** Takes frame `id` into use, on its page of the section. */
  select(id) {
    const now = current();
    const page = now ? now.section.canvas.pages.findIndex((p) => p.frames.some((f) => f.id === id)) : -1;
    if (page < 0) return;
    pagesCanvas.letGo();
    use({ section: now.section, page }, id);
    const el = document.querySelector('#live-pages .frame-box.in-use');
    if (el) pagesCanvas.show(el.getBoundingClientRect());
    focusDocument();
  },
  /** Changes the frame in use: `set(frame)` gives the new one. */
  change(set, label) {
    withFrame(({ id }) => alter((state, section) => changeFrame(state, section, id, set, label)));
  },
  /** 'front', 'forward', 'backward' or 'back', of the frame in use or `id`. */
  layer(where, id = ui.frame) {
    alter((state, section, now) => {
      const i = now.frames.findIndex((f) => f.id === id);
      const next = i < 0 ? now.frames : moveLayer(now.frames, i, where);
      return next.every((f, k) => f === now.frames[k]) ? null : setLayers(state, section, now.page, next);
    });
  },
  /** One earlier (-1) or later (1) in the reading order. */
  reading: (delta, id = ui.frame) => alter((state, section) => moveReading(state, section, id, delta)),
  lock(id = ui.frame) {
    alter((state, section) => changeFrame(state, section, id, (f) => ({ ...f, locked: !f.locked }), 'Lock frame'));
  },
  remove,
  fit: () => withFrame(({ id }) => fit(id)),
  /** The frames of the page in use whose content is cut off at the bottom,
   * by id. */
  async cutOff() {
    const now = current();
    const shown = now ? now.frames.filter((f) => f.content.type === 'blocks') : [];
    if (!shown.length) return new Set();
    const boxes = await pagesCanvas.boxes(shown.flatMap((f) => f.content.blocks));
    const low = shown.map((f) => lowest(now.section, f, boxes));
    return new Set(shown.filter((f, i) => low[i] !== null && low[i] - (f.inset || 0) > f.rect.y + f.rect.h + 3).map((f) => f.id));
  },
  /** Starts drawing `kind`, or stops with null. */
  tool: () => ui.tool,
  setTool,
  newPage,
  deletePage,
};

export function initCanvas() {
  setCanvasHost({
    press,
    key,
    holds: () => Boolean(current()) && !ui.typing,
    section: (page) => pageAt(page)?.section.node.attrs || null,
    beside: (block) => frameOfBlock(doc(), block)?.frame.content.blocks || null,
    width(block) {
      const frame = frameOfBlock(doc(), block)?.frame;
      return frame ? pt(frame.rect.w - 2 * (frame.inset || 0)) : null;
    },
    figure() {
      const now = !ui.typing && current();
      const kind = now?.frame && kindOf(now.section, now.frame);
      return kind === 'image' || kind === 'chart' ? { kind, block: now.frame.content.blocks[0] } : null;
    },
  });
  setFrameInserter(insertFramed);
  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', onUp);
  on('caret-drawn', followCaret);
  on('document-changed', check);
  on('document-loaded', () => use(null));
  on('pages-zoomed', draw);
  on('editor-mode', draw);
  on('final-text', draw);
  on('pages-laid', async () => {
    check();
    const now = current();
    if (!now || now.index < 0) return;
    if (ui.reveal) {
      ui.reveal = false;
      pagesView.go(now.index);
    }
    const waiting = ui.fit;
    if (waiting && (await fit(waiting.id, waiting.step)) && ui.fit === waiting) ui.fit = null;
  });
}
