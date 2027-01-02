// The page editor (Phase 7 part 3): the document on its real pages, laid
// out like the PDF in the render worker, with a blinking caret where you
// click and a selection that can run over many pages. It is the editor the
// window starts with; the classic editor stays under View. Part 4 adds the
// keyboard: arrow keys, Home and End move the caret (Shift selects), and
// Ctrl+C copies the selection.
//
// Phase 9 part 1: typing on the pages. Letters, Backspace and Delete in a
// paragraph's or heading's text change the classic editor's document (it
// stays hidden), so they reach the app core, undo and the pages exactly as
// the classic editor's own edits do; the caret then follows that editor's
// selection onto the new pages. Where the pages can't edit yet (an
// equation, say), a key carries the caret over
// to the classic editor at the same place, so no work waits on them.
//
// Part 2: Enter and Shift+Enter, empty lines (they hold a caret), undo and
// redo (the caret goes to what changed), cut and paste.
//
// Part 3: formatting (Ctrl+B, I, U and the Home tab) acts on the page
// selection; typing in list items and in captions (plain text, as the
// classic editor's caption box takes it).
//
// Part 4: the Bangla and Arabic input methods. The keyboard's focus is a
// small text box kept at the caret (`#page-input`), so an input method
// works there as in any text box: what it composes shows in the box at
// the caret, and the letters it gives go in when it gives them. Keys that
// type more than one letter, or with AltGr, arrive the same way. Delete
// takes a whole letter (a conjunct with its signs); Backspace one
// character, as it was typed.
//
// Phase 10 part 1: table cells. A table shows a Calc table, so a cell's
// text is Calc's, not the report's. A letter typed in a cell, F2 or a
// double-click opens a small box over the cell with what it holds (a
// formula with its =), as Excel's cell editor does; Enter, Tab or a click
// elsewhere puts it into Calc, and the table on the pages follows. Escape
// leaves the cell as it was; Delete empties it; Tab and Enter step from
// cell to cell. Column names stay Calc's to change.
//
// Part 4: pictures and charts. A click on one selects it: a frame with
// handles. Dragging a handle sets its width (a picture's percent of the
// column, a chart's half or full width), Delete removes it, the arrow keys
// step past it, all through the classic editor's document, so Ctrl+Z
// undoes them. Zoom: Ctrl+wheel, Ctrl+plus and minus, Ctrl+0, and the zoom
// box beside the editor buttons.

// Part 2: table rows and columns. A right-click on a cell opens a menu
// (insert a row above or below, delete the row, insert a column left or
// right, delete the column, the table's layout, Open in Calc); each change
// is one Calc step, so Ctrl+Z undoes it. Tab in the last cell adds a row.
// The insert buttons (table, chart, picture, equation, value, link, page
// break, section) go in at the caret on the pages.
import { call, callInOrder, settled } from './ipc.js';
import { $, h, fill, show, svgUrl, toast, columnLetter } from './dom.js';
import { pickPicture } from './pictures.js';
import { on, emit, store, setState } from './store.js';
import {
  blockMoves,
  dropAt,
  editorCommands,
  editorView,
  focusEditor,
  documentIsBlank,
  openEquation,
  openItemAtCursor,
  pageText,
  reportPaste,
  selectedText,
  deletedBetween,
  undo,
  redo,
  reportFind,
  reportProof,
  setFormatRunner,
  setInsertRunner,
  TABLE_LAYOUTS,
  TABLE_LINES,
} from './editor.js';
import { pasteHere, readClip, setPasteRunner, takeMode } from './pasting.js';
import { setCellFromPages, tableEditFromPages, mergeFromPages, dialog } from './calc.js';
import {
  PX_PER_PT,
  toPoints,
  caretStyle,
  shadeStyle,
  boxesByPage,
  isTypingKey,
  isInputMethodKey,
  pagesWanting,
  caretKey,
  keepsGoal,
  isCopyKey,
  isSelectAllKey,
  isCutKey,
  undoKey,
  formatKey,
  editPlainText,
  scrollToShow,
  cellStep,
  pivotGroupItems,
  cellOf,
  addsRow,
  cellAfterEdit,
  cellChanges,
  cellMenuEdits,
  cellMenuMerges,
  cellMerges,
  editFrom,
  marginAt,
  RUNNING_FIELDS,
  dateChoices,
  PICTURE_MM,
  PLACES,
  resizedEdges,
  runningToText,
  textToRunning,
  sameRunning,
  figureAt,
  columnWidthPt,
  equationAt,
  picturesOf,
  draggedWidth,
  widthPercent,
  chartWidthFor,
  ZOOMS,
  zoomStep,
  zoomKey,
  fitZoom,
  pageUnder,
  pageShown,
} from './pagemath.js';
import { runningOf, runningPages } from './pagelook.js';
import { pivotFigureAt, showRowsBehind } from './rowsbehind.js';
import { startList } from './recent.js';
import { askWriting } from './writing.js';

/** A4 in points, for the empty sheet before the first layout. */
const A4 = [595.28, 841.89];

/** How long typing must pause before the pages are laid out from nothing
 * again to check them. */
const RECHECK_AFTER_MS = 1500;
/** Space left above a page that was jumped to (CSS pixels). */
const PAGE_TOP = 12;
/** How often to ask whether that check has ended. */
const RECHECK_POLL_MS = 250;

const live = {
  mode: 'pages',
  /** The pages show the final text, only to be read (`pagesFinal`). */
  final: false,
  /** One entry per page: { w, h, url, stale, loading, el }. */
  pages: [],
  busy: false,
  again: false,
  timer: 0,
  /** Lays the pages out again from nothing once typing pauses (see
   * `recheck`). */
  recheckTimer: 0,
  /** Where the selection starts and the caret is (answers of live_caret
   * and live_move). */
  anchor: null,
  focus: null,
  /** The distance across (points) that Up and Down aim for while pressed
   * in a row. */
  goal: null,
  /** Keys wait for the one before them, and the first ones for the first
   * report; `pendingKeys` counts them, so a held key can't pile up work. */
  keys: new Promise((ready) => {
    on('document-loaded', ready);
  }),
  pendingKeys: 0,
  dragging: false,
  /** The latest point dragged to, and whether a lookup is under way. */
  point: null,
  tracking: false,
  visible: new Set(),
  observer: null,
  scrollTimer: 0,
  /** After typing on the pages, the caret follows the classic editor's
   * selection (see `followEditor`) until a click or a key moves it. */
  follow: false,
  /** While typing in a caption (part 3): `{ block, anchor, head }`, the
   * selection in its text (UTF-16 offsets), which is not editor text. */
  caption: null,
  /** Bumped whenever the caret is placed, so a late answer is dropped. */
  placeToken: 0,
  placing: false,
  /** Phase 10 part 1: the box open over a table cell `{ box, cell, info }`,
   * and the cell the caret goes to once the pages show a cell's new
   * value. */
  cellBox: null,
  cellTarget: null,
  /** The place of a click, while the app core still looks it up. */
  landing: null,
  /** The latest click's caret lookup (a double-click waits for it), and
   * all that a press of the mouse on the pages set off. */
  click: null,
  press: null,
  /** Phase 11 part 6: the mouse went down on the selected text: `{ x, y,
   * on, hit }`, `on` once it moved (the text is being dragged) and `hit`
   * the place under it. */
  carry: null,
  /** The header or footer box open on a page (Phase 10 part 3). */
  running: null,
  /** Phase 10 part 4: the pages' zoom (1 is 100%), the selection's boxes
   * as last drawn (drawn again at a new zoom), each page's pictures and
   * charts as last asked for (a Map of page to boxes, dropped when the
   * page changes), the one selected (`{ block, page, left, top, right,
   * bottom }`) and a handle being dragged. */
  zoom: 1,
  wheel: 0,
  shade: [],
  figures: new Map(),
  figure: null,
  drag: null,
  /** Phase 11: what the find bar marks: its matches, the current one, the
   * boxes as last drawn, and whether to bring the current one on screen. */
  found: { places: [], current: -1, marks: [], go: false },
  /** Phase 11 part 5: the underlines as last drawn, `{ marks, look }`. */
  proof: { marks: [], look: null },
  /** Phase TC: the words with comments, the same way. */
  comments: { marks: [], look: null },
  /** Phase 11 part 4: two pages side by side, and then the zoom before it
   * and the one it set (`{ before, set }`), to go back to. */
  two: null,
  /** Counts the layouts shown, so pictures asked for by the thumbnails
   * give way to typing. */
  layouts: 0,
  /** Phase 14: the page (1-based) each section starts on, `{ id, page }`,
   * and the blocks of the frame clicked in, which a click and the
   * selection dragged from it stay in (null: the whole page). */
  sections: [],
  within: null,
};

/** Phase 14: what happens on free-layout pages is `canvasedit.js`'s. */
let canvas = {
  /** The mouse went down at `point`: true when that was all, or the text
   * the caret is to stay in (as `beside`), or null on an ordinary page. */
  press: () => null,
  /** A key; true when it was for a frame. */
  key: () => false,
  /** Whether a frame, or an empty free-layout page, is in use with no caret
   * in text. */
  holds: () => false,
  /** The section (`attrs`) whose free-layout page `page` is, or null. */
  section: () => null,
  /** The text in the same frame as `block`, `{ blocks, tries(point) }`: its
   * blocks, and the places to look for a caret near `point`, best first.
   * Null in ordinary text. */
  beside: () => null,
  /** Up or Down (`step`) went from caret `from` to `to`, `goal` across:
   * where it goes instead in linked frames, `{ point, within, goal }`, or
   * null. */
  onward: () => null,
  /** The width (points) for what is in the frame of `block`, or null. */
  width: () => null,
  /** The picture or chart that is all the frame in use holds, `{ kind,
   * block }`, or null. */
  figure: () => null,
};

export function setCanvasHost(host) {
  canvas = host;
}

/** CSS pixels per point at the pages' zoom. */
function scale() {
  return PX_PER_PT * live.zoom;
}

export function editorMode() {
  return live.mode;
}

/** Shows the pages or the classic editor. */
export function setEditorMode(mode) {
  live.mode = mode === 'classic' ? 'classic' : 'pages';
  const pages = live.mode === 'pages';
  // The note of a hand-over (`typeHere`) goes with any change of view.
  if ($('back-to-pages')) show($('back-to-pages'), false);
  show($('page-editor'), pages);
  show($('classic-editor'), !pages);
  if ($('page-zoom')) show($('page-zoom'), pages);
  $('btn-view-pages').classList.toggle('btn-active', pages);
  $('btn-view-pages').setAttribute('aria-pressed', String(pages));
  $('btn-view-classic').classList.toggle('btn-active', !pages);
  $('btn-view-classic').setAttribute('aria-pressed', String(!pages));
  if (pages) {
    window.clearTimeout(live.timer);
    startCaret();
    relayout();
    focusPages();
  } else {
    endLive();
    focusEditor();
  }
  emit('editor-mode', live.mode);
}

/** The editor picked under View, as kept with the user's writing settings;
 * null until they are read. */
let picked = null;
/** Whether the window has gone to it. */
let started = false;

/** Goes to the editor picked under View, and starts with it from now on. A
 * hand-over to the other editor, or a jump that needs it, picks nothing. */
function pickEditor(mode) {
  const other = mode !== picked;
  picked = mode;
  started = true;
  setEditorMode(mode);
  if (other) askWriting('set_writing_settings', { classic_editor: mode === 'classic' });
}

function takePicked({ classic_editor }) {
  picked = classic_editor ? 'classic' : 'pages';
  startPicked();
}

/** The window starts with the pages, and goes to the editor picked last once
 * the settings and the first report are there. A pick in another window
 * changes nothing here. */
function startPicked() {
  if (started || picked === null || !editorView()) return;
  started = true;
  if (picked !== live.mode) setEditorMode(picked);
}

/** Puts the keyboard in the editor on show. */
export function focusDocument() {
  if (live.mode === 'pages') focusPages();
  else focusEditor();
}

// ---------------------------------------------------------------- layout

/** Lays the document out again and fetches the pictures of changed pages
 * that are on screen. One layout at a time; changes during one ask for one
 * more. */
async function relayout() {
  if (live.mode !== 'pages') return;
  if (!live.pages.length) showPaper();
  // The first report is still on its way.
  if (!editorView()) return;
  if (live.busy) {
    live.again = true;
    return;
  }
  live.busy = true;
  // Edits from the classic editor go to the app core in order; lay out
  // only once the last of them is in, or the pages miss what was typed
  // just before switching to them.
  await settled();
  const r = await call('live_layout', { accepted: live.final });
  live.busy = false;
  if (live.mode === 'pages') {
    if (r.kind === 'live_pages') {
      live.sections = r.sections;
      setPages(r.sizes, r.changed);
      show($('live-warning'), r.warnings.length > 0);
      $('live-warning').textContent = r.warnings.join(' ');
    } else if (r.kind === 'error') {
      show($('live-warning'), true);
      $('live-warning').textContent = r.message;
    }
  }
  if (live.again) {
    live.again = false;
    relayout();
  } else if (r.kind === 'live_pages') {
    window.clearTimeout(live.recheckTimer);
    live.recheckTimer = window.setTimeout(recheck, RECHECK_AFTER_MS);
  }
}

/** Each key's layout starts from the one before; once typing pauses, the
 * render worker lays the pages out from nothing in the background and any
 * page that differs is drawn again (Phase 8 part 4). Clicks and keys go on
 * meanwhile; a change stops the check. Nothing happens on screen when the
 * pages were right, which is nearly always. */
async function recheck() {
  if (live.mode !== 'pages' || live.busy) return;
  const r = await call('live_recheck');
  if (live.mode !== 'pages') return;
  if (r.kind === 'live_checking') {
    if (!live.busy) live.recheckTimer = window.setTimeout(recheck, RECHECK_POLL_MS);
  } else if (r.kind === 'live_pages' && (r.changed.length || r.sizes.length !== live.pages.length)) {
    live.sections = r.sections;
    setPages(r.sizes, r.changed);
  }
}

/** An empty sheet until the first pages are laid out. */
function showPaper() {
  if ($('live-pages').firstChild) return;
  const sheet = h('div', { class: 'live-page live-paper' });
  sizeSheet(sheet, A4);
  fill($('live-pages'), sheet);
}

/** The recent reports, on the first page while nothing is written. */
function showStart() {
  const list = $('live-pages').querySelector('.start-recent');
  if (!documentIsBlank() || store.state.file_name) {
    if (list) list.remove();
  } else if (!list && live.pages.length) {
    const start = startList();
    if (start) live.pages[0].el.append(start);
  }
}

/** Makes one sheet per page at its size and marks changed pages for a new
 * picture. When a page changed, positions from the layout before no longer
 * hold, so the caret and selection are placed again where they were drawn
 * (a layout or the check when typing pauses can land just after a click,
 * Phase 8 part 5). */
function setPages(sizes, changed) {
  const before = live.pages.length;
  live.layouts += 1;
  // After typing, the caret goes where the edit left it, once the layout
  // has every key typed so far.
  if (live.cellTarget) {
    if (!live.again) placeCell(live.cellTarget);
  } else if (live.follow) {
    if (!live.again) followEditor();
  } else if (changed.length || sizes.length !== live.pages.length) placeAgain();
  const host = $('live-pages');
  if (host.querySelector('.live-paper')) fill(host);
  while (live.pages.length > sizes.length) {
    const p = live.pages.pop();
    if (p.url) URL.revokeObjectURL(p.url);
    live.observer.unobserve(p.el);
    p.el.remove();
  }
  sizes.forEach(([w, ht], i) => {
    let p = live.pages[i];
    if (!p) {
      const img = h('img', { class: 'live-page-img', alt: `Page ${i + 1}`, draggable: 'false' });
      const el = h('div', { class: 'live-page', 'data-page': String(i) }, img, h('div', { class: 'live-comments' }), h('div', { class: 'live-marks' }), h('div', { class: 'live-proofs' }), h('div', { class: 'live-changes' }), h('div', { class: 'live-hidden' }), h('div', { class: 'live-shade' }), h('div', { class: 'live-caret hidden' }));
      p = { w, h: ht, url: null, stale: true, loading: false, el, img };
      live.pages.push(p);
      host.append(el);
      live.observer.observe(el);
    }
    p.w = w;
    p.h = ht;
    sizeSheet(p.el, [w, ht]);
  });
  showStart();
  for (const i of changed) if (live.pages[i]) live.pages[i].stale = true;
  // The pictures' boxes of changed pages are asked for again on use.
  if (sizes.length !== before) live.figures.clear();
  for (const i of changed) live.figures.delete(i);
  if (live.figure && (changed.length || sizes.length !== before)) refreshFigure();
  if (live.found.places.length && !live.again) markFound();
  emit('page-count', sizes.length);
  emit('pages-laid');
  fetchPictures();
}

/** Sizes a page's sheet on screen from its size in points. */
function sizeSheet(el, [w, ht]) {
  el.style.width = `${w * scale()}px`;
  el.style.height = `${ht * scale()}px`;
}

/** Fetches the pictures of pages on or near the screen that need one, then
 * of the pages in `more` (thumbnails on screen), which are dropped once a
 * newer layout is shown: the panel asks again when typing pauses. */
async function fetchPictures(more = [], layout = live.layouts) {
  const wanted = [...live.visible].sort((a, b) => a - b);
  if (layout === live.layouts) wanted.push(...more);
  const batch = pagesWanting(live.pages, wanted);
  if (!batch.length) return;
  for (const i of batch) {
    live.pages[i].loading = true;
    live.pages[i].stale = false;
  }
  const r = await call('live_svgs', { pages: batch });
  batch.forEach((i, n) => {
    const p = live.pages[i];
    if (!p) return;
    p.loading = false;
    if (r.kind !== 'live_svgs' || !r.svgs[n]) {
      p.stale = true;
      return;
    }
    if (p.url) URL.revokeObjectURL(p.url);
    p.url = svgUrl(r.svgs[n]);
    p.img.src = p.url;
  });
  if (r.kind !== 'live_svgs') return;
  emit('page-pictures');
  fetchPictures(more, layout);
}

/** Drops the page sheets and their pictures. */
function forgetPages() {
  clearCaret();
  for (const p of live.pages) if (p.url) URL.revokeObjectURL(p.url);
  live.figure = null;
  live.drag = null;
  live.figures.clear();
  live.pages = [];
  live.visible.clear();
  if (live.observer) live.observer.disconnect();
  fill($('live-pages'));
}

function endLive() {
  closeRunningBox();
  window.clearTimeout(live.timer);
  window.clearTimeout(live.recheckTimer);
  forgetPages();
  call('live_end');
}

// ---------------------------------------------------------------- caret and selection

function clearCaret() {
  live.follow = false;
  live.placeToken += 1;
  live.anchor = null;
  live.focus = null;
  live.goal = null;
  live.dragging = false;
  drawShade([]);
  for (const c of document.querySelectorAll('#live-pages .live-caret')) show(c, false);
}

/** Before any click or key, the caret is where the classic editor's cursor
 * is: the start of a report just opened (see `follow`). Keys typed before
 * the first pages show go in there too. */
function startCaret() {
  clearCaret();
  live.caption = null;
  live.follow = true;
}

/** After the pages changed: looks the caret (and the selection's start)
 * up again at the spot on the page where it was drawn, or drops it when
 * that spot no longer holds text. */
async function placeAgain() {
  const { anchor, focus } = live;
  const same = anchor === focus;
  clearCaret();
  if (!focus || !focus.at) return;
  live.focus = focus;
  const spot = (at) => at && { page: at.page, x: at.x, y: (at.top + at.bottom) / 2 };
  const [newFocus, newAnchor] = await Promise.all([
    caretAt(spot(focus.at), canvas.beside(focus.block)),
    same || !anchor || !anchor.at ? null : caretAt(spot(anchor.at), canvas.beside(anchor.block)),
  ]);
  // A click or key since then placed the caret itself.
  if (live.focus !== focus) return;
  live.focus = newFocus;
  live.anchor = same ? newFocus : newAnchor || newFocus;
  if (!newFocus) {
    live.anchor = null;
    return;
  }
  drawCaret(newFocus.at);
  if (live.anchor !== live.focus) await select();
}

function drawCaret(at) {
  for (const c of document.querySelectorAll('#live-pages .live-caret')) show(c, false);
  const p = at && live.pages[at.page];
  if (!p) return;
  const caret = p.el.querySelector('.live-caret');
  Object.assign(caret.style, caretStyle(at, scale()));
  // Start the blink again, so the caret shows at once where it moved to.
  caret.classList.remove('blink');
  void caret.offsetWidth;
  caret.classList.add('blink');
  show(caret, true);
  placeInput(caret);
  emit('caret-drawn');
}

/** The text box that has the keyboard while the pages show (part 4). */
function pageInput() {
  return $('page-input');
}

/** Gives the pages the keyboard: their text box, so input methods work. */
function focusPages() {
  pageInput().focus({ preventScroll: true });
}

/** Moves the text box to the caret (`caret`, the drawn caret), so an input
 * method shows what it composes and its list of choices there. Without a
 * caret, the box waits at the top of what is on screen. */
function placeInput(caret = null) {
  const box = pageInput();
  const editor = $('page-editor');
  const outer = editor.getBoundingClientRect();
  if (caret) {
    const r = caret.getBoundingClientRect();
    box.style.left = `${Math.round(r.left - outer.left + editor.scrollLeft)}px`;
    box.style.top = `${Math.round(r.top - outer.top + editor.scrollTop)}px`;
    box.style.height = `${Math.max(12, Math.round(r.height))}px`;
    box.style.fontSize = `${Math.max(10, Math.round(r.height * 0.75))}px`;
  } else {
    box.style.left = `${Math.round(editor.scrollLeft)}px`;
    box.style.top = `${Math.round(editor.scrollTop)}px`;
  }
}

function drawShade(boxes) {
  live.shade = boxes;
  emit('selection-changed');
  const byPage = boxesByPage(boxes);
  live.pages.forEach((p, i) => {
    const shade = p.el.querySelector('.live-shade');
    const list = byPage.get(i) || [];
    if (!list.length && !shade.firstChild) return;
    fill(
      shade,
      list.map((b) => {
        const box = h('div', { class: 'live-shade-box' });
        Object.assign(box.style, shadeStyle(b, scale()));
        return box;
      }),
    );
  });
}

/** The page under a mouse position and the point on it, if any. */
function pointAt(clientX, clientY) {
  const rects = live.pages.map((p) => p.el.getBoundingClientRect());
  const page = pageUnder(rects, clientX, clientY);
  if (page < 0) return null;
  const { w, h: ht } = live.pages[page];
  return { page, ...toPoints(rects[page], [w, ht], clientX, clientY) };
}

/** The caret for a click at `point`; with `within` (`canvas.beside`'s), in
 * that text alone. */
async function caretAt(point, within = null) {
  for (const at of within ? within.tries(point) : [point]) {
    const r = await call('live_caret', within ? { ...at, blocks: within.blocks } : at);
    // A layout that was stopped (too slow) is gone: lay the pages out again.
    if (r.kind === 'error') relayout();
    if (r.kind !== 'live_caret') return null;
    if (r.caret) return r.caret;
  }
  return null;
}

async function select() {
  if (!live.anchor || !live.focus) return;
  const r = await call('live_select', { from: live.anchor.pos, to: live.focus.pos });
  if (r.kind === 'live_selection') drawShade(r.boxes);
}

async function onMouseDown(e) {
  if (e.button !== 0 || !e.target.closest('.live-page')) return;
  e.preventDefault();
  focusPages();
  if (!live.pages.length) return;
  live.follow = false;
  // A change to a table that the pages don't show yet moves the caret no more.
  live.cellTarget = null;
  live.placeToken += 1;
  const handle = e.target.closest('.live-fig-handle');
  if (handle && live.figure) {
    startResize(handle.dataset.handle, e.clientX);
    return;
  }
  const point = pointAt(e.clientX, e.clientY);
  if (!point) return;
  live.within = null;
  const ours = canvas.press(e, point);
  if (ours === true) {
    clearCaret();
    live.caption = null;
    selectFigure(null);
    return;
  }
  live.within = ours;
  const extend = e.shiftKey && live.anchor;
  if (!extend && e.detail < 2 && onShade(point)) {
    live.carry = { x: e.clientX, y: e.clientY, on: false, hit: null };
    return;
  }
  live.dragging = true;
  live.click = caretAt(point, live.within);
  // Part 4: a click on a picture or chart selects it.
  const landing = Promise.all([figuresOn(point.page), live.click]);
  live.landing = landing;
  let figures;
  let hit;
  try {
    [figures, hit] = await landing;
  } finally {
    if (live.landing === landing) live.landing = null;
  }
  const figure = !extend && figureAt(picturesOf(figures), point);
  if (figure) {
    live.dragging = false;
    selectFigure(figure);
    return;
  }
  selectFigure(null);
  if (!hit) return;
  if (!extend) {
    live.anchor = hit;
    drawShade([]);
  }
  live.focus = hit;
  live.goal = null;
  drawCaret(hit.at);
  if (extend) select();
}

function onMouseMove(e) {
  if (live.drag) {
    dragResize(e.clientX);
    return;
  }
  if (live.carry) {
    carryTo(e);
    return;
  }
  if (!live.dragging && live.shade.length) {
    const point = pointAt(e.clientX, e.clientY);
    $('page-editor').classList.toggle('over-shade', Boolean(point) && onShade(point));
  }
  if (!live.dragging || !live.anchor) return;
  live.point = pointAt(e.clientX, e.clientY);
  edgeScroll(e.clientY);
  track();
}

/** Follows the mouse while selecting or dragging text: one lookup at a
 * time, always for the latest point. */
async function track() {
  if (live.tracking || !live.point) return;
  live.tracking = true;
  const point = live.point;
  live.point = null;
  const hit = await caretAt(point, live.within);
  if (live.carry) showDrop(hit);
  else if (hit && live.anchor && live.dragging) {
    live.focus = hit;
    // What asked for the caret since the press has the classic editor's
    // selection where the drag began.
    live.follow = false;
    drawCaret(hit.at);
    await select();
  }
  live.tracking = false;
  if (live.point) track();
}

/** Scrolls while the mouse is dragged near the top or bottom edge, so a
 * selection can reach pages off screen. */
function edgeScroll(clientY) {
  const box = $('page-editor').getBoundingClientRect();
  const edge = 40;
  const step = clientY < box.top + edge ? -24 : clientY > box.bottom - edge ? 24 : 0;
  window.clearInterval(live.scrollTimer);
  const moving = () => live.dragging || live.carry;
  if (!step || !moving()) return;
  live.scrollTimer = window.setInterval(() => {
    if (!moving()) return window.clearInterval(live.scrollTimer);
    $('page-editor').scrollTop += step;
  }, 30);
}

function onMouseUp(e) {
  if (live.drag) endResize();
  live.dragging = false;
  window.clearInterval(live.scrollTimer);
  const { press, carry } = live;
  live.press = null;
  if (carry) endCarry(e);
  else if (press) {
    press.then(async () => {
      while (live.tracking) await pause();
      if (live.focus) emit('mouse-selected');
    });
  }
}

const pause = () => new Promise((done) => window.setTimeout(done, 10));

// ---------------------------------------------------------- dragging the selected text

/** How far (CSS pixels) the mouse moves before a press is a drag. */
const DRAG_FROM = 4;

/** Whether a point on a page is on the selected text. */
function onShade({ page, x, y }) {
  return live.shade.some((b) => b.page === page && x >= b.left && x <= b.right && y >= b.top && y <= b.bottom);
}

/** The mouse moved with the button down on the selected text. */
function carryTo(e) {
  const { carry } = live;
  carry.on = carry.on || Math.hypot(e.clientX - carry.x, e.clientY - carry.y) >= DRAG_FROM;
  if (!carry.on) return;
  $('page-editor').classList.add('carrying');
  $('page-editor').classList.toggle('copying', e.ctrlKey);
  live.point = pointAt(e.clientX, e.clientY);
  edgeScroll(e.clientY);
  track();
}

/** Shows where the text would go in (null: nowhere). */
function showDrop(hit) {
  if (live.carry) live.carry.hit = hit;
  for (const el of document.querySelectorAll('#live-pages .live-drop')) el.remove();
  const p = hit && hit.at && live.pages[hit.at.page];
  if (!p) return;
  const line = h('div', { class: 'live-drop' });
  Object.assign(line.style, caretStyle(hit.at, scale()));
  p.el.append(line);
}

function dropCarry() {
  live.carry = null;
  live.point = null;
  showDrop(null);
  $('page-editor').classList.remove('carrying', 'copying', 'over-shade');
}

/** The button was let go: the text goes in there (with Ctrl, a copy), or,
 * when the mouse never moved, it was a click. */
async function endCarry(e) {
  const { carry } = live;
  const { clientX, clientY, ctrlKey: copy } = e;
  if (!carry.on) {
    dropCarry();
    const point = pointAt(clientX, clientY);
    live.click = point ? caretAt(point) : null;
    const hit = await live.click;
    if (!hit) return;
    live.anchor = hit;
    live.focus = hit;
    live.goal = null;
    drawShade([]);
    drawCaret(hit.at);
    emit('mouse-selected');
    return;
  }
  // The place under the mouse now, not where it was a moment ago.
  while (live.tracking && live.carry === carry) await pause();
  if (live.carry !== carry) return;
  dropCarry();
  if (carry.hit) live.keys = live.keys.then(() => dropOnPage(carry.hit, copy));
}

/** Moves (or copies) the selected text to `hit`. */
async function dropOnPage(hit, copy) {
  await caughtUp();
  const at = await editPlace(hit);
  if (!at || at.slot === 'caption' || !(await editorTakesCaret()) || live.caption) {
    live.caption = null;
    live.follow = false;
    toast('Text can be dragged within paragraphs, headings and lists. Use Ctrl+X and Ctrl+V for captions.');
    return;
  }
  if (!dropAt(at, copy)) return;
  live.follow = true;
  live.goal = null;
  drawShade([]);
  relayout();
  focusPages();
}

// ---------------------------------------------------------------- keys

async function onKeyDown(e) {
  // An input method composing: its keys go to the text box (part 4).
  if (isInputMethodKey(e)) return;
  if (live.landing && !e.ctrlKey && !e.altKey && !e.metaKey) {
    // A click is still finding its place: the key waits, or it would go
    // where the caret was before.
    e.preventDefault();
    const { target, key, code, shiftKey } = e;
    const again = () => target.dispatchEvent(new KeyboardEvent('keydown', { key, code, shiftKey, bubbles: true, cancelable: true }));
    live.landing.then(again, again);
    return;
  }
  const zoom = zoomKey(e);
  if (zoom) {
    e.preventDefault();
    setZoom(zoom === 'reset' ? 1 : zoomStep(live.zoom, zoom === 'in' ? 1 : -1));
    return;
  }
  if (live.figure && figureKey(e)) return;
  if (canvas.key(e)) return;
  // Ctrl+K: a link on the selected words, or the link at the caret
  // changed (part 5), as in the classic editor.
  if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    editorCommands.link();
    return;
  }
  if (e.key === 'Escape') {
    if (live.carry) {
      dropCarry();
      return;
    }
    if (!live.focus) return;
    live.follow = false;
    if (live.anchor) drawShade([]);
    live.anchor = live.focus;
    return;
  }
  const cell = cellOf(live.focus);
  if (cell && cellKey(e, cell)) return;
  const move = caretKey(e);
  if (move) {
    e.preventDefault();
    queueKey(() => moveCaret(move.step, move.extend));
    return;
  }
  if (isCopyKey(e)) {
    e.preventDefault();
    queueKey(copySelection);
    return;
  }
  if (isSelectAllKey(e)) {
    e.preventDefault();
    queueKey(selectAll);
    return;
  }
  // Undo, redo and cut change the report: like typed keys, they wait for
  // the keys before them and are never dropped.
  const history = undoKey(e);
  if (history) {
    e.preventDefault();
    live.keys = live.keys.then(() => undoOnPage(history === 'redo'));
    return;
  }
  if (isCutKey(e)) {
    e.preventDefault();
    live.keys = live.keys.then(cutSelection);
    return;
  }
  const mark = formatKey(e);
  if (mark) {
    e.preventDefault();
    live.keys = live.keys.then(() => formatOnPage(() => editorCommands[mark]()));
    return;
  }
  // Phase WP: Tab types a tab, which goes to the paragraph's next stop; at
  // the start of a list item Tab and Shift+Tab move the item in and out.
  if (e.key === 'Tab' && !e.ctrlKey && !e.altKey && !e.metaKey && (!e.shiftKey || live.focus?.slot?.item)) {
    e.preventDefault();
    const back = e.shiftKey;
    live.keys = live.keys.then(() => typeOnPage(back ? 'untab' : 'tab', '\t'));
    return;
  }
  if (!isTypingKey(e)) return;
  e.preventDefault();
  const { key } = e;
  const kind = pageEdit(e);
  // Typed keys are never dropped: each waits for the one before it.
  live.keys = live.keys.then(() => (kind ? typeOnPage(kind, key) : typeHere(key)));
}

/** What a typing key does on the pages: 'text', 'back', 'delete',
 * 'enter' or 'line' (Shift+Enter), or null when it hands over to the
 * classic editor. */
function pageEdit(e) {
  if (e.key === 'Backspace') return 'back';
  if (e.key === 'Delete') return 'delete';
  if (e.key === 'Enter') return e.shiftKey ? 'line' : 'enter';
  return 'text';
}

/** Ctrl+V (or anything else that pastes) on the pages: goes in at the
 * caret as a paste into the classic editor does (`pasting.js`). A table
 * cell takes the first cell's text, and a caption the text on one line. */
function onPaste(e) {
  if (!e.clipboardData) return;
  e.preventDefault();
  const clip = readClip(e.clipboardData);
  const mode = takeMode();
  const cell = cellOf(live.focus);
  if (cell) {
    if (clip.text) live.keys = live.keys.then(() => editCell(cell, clip.text.split(/\r?\n/)[0].split('\t')[0]));
    else toast('A table cell takes text only. Click in the text to paste a picture.');
    return;
  }
  const insert = () => pasteHere(clip, mode).then(() => true);
  live.keys = live.keys.then(() => editOnPage((caption) => (caption ? captionEdit(caption, 'text', clip.text.replace(/\s+/g, ' ')) : insert()), '', insert));
}

/** The last paste changed (`pasting.js`): like undo, after the keys before
 * it, and the pages follow. */
function pasteRunner(command) {
  if (live.mode !== 'pages') return command();
  live.keys = live.keys.then(async () => {
    await caughtUp();
    if (!(await command())) return;
    live.caption = null;
    live.follow = true;
    live.goal = null;
    drawShade([]);
    relayout();
    focusPages();
  });
  return undefined;
}

/** Runs a key's work after the keys before it. A key held down repeats
 * faster than the layout may answer: past a few waiting, more are
 * dropped. */
function queueKey(work) {
  if (live.pendingKeys >= 3) return;
  live.pendingKeys += 1;
  live.keys = live.keys
    .then(async () => {
      await caughtUp();
      if (live.pages.length) live.follow = false;
      return work();
    })
    .finally(() => {
      live.pendingKeys -= 1;
    });
}

/** Moves the caret one `step`; with `extend`, the selection grows or
 * shrinks with it, else it goes. Before any click, the caret starts at the
 * document's start. */
async function moveCaret(step, extend) {
  if (!live.pages.length) return;
  const from = live.focus;
  const vertical = keepsGoal(step);
  const before = caretScreenTop();
  if (from && vertical && live.goal === null) live.goal = from.at ? from.at.x : null;
  const args = from
    ? { pos: from.pos, at: from.at, step, goal: vertical ? live.goal : null }
    : { pos: { run: 0, offset: 0 }, at: null, step: 'doc_start', goal: null };
  const r = await call('live_move', args);
  if (r.kind === 'error') relayout();
  if (r.kind !== 'live_caret' || !r.caret || live.focus !== from) return;
  let to = r.caret;
  const onward = canvas.onward(step, from, to, live.goal);
  if (onward) {
    to = (await caretAt(onward.point, onward.within)) || to;
    if (live.focus !== from) return;
    live.goal = onward.goal;
  }
  if (!vertical) live.goal = null;
  if (!extend || !live.anchor) live.anchor = to;
  live.focus = to;
  drawCaret(to.at);
  // Page Up and Page Down keep the caret at the same height on screen.
  const after = caretScreenTop();
  if ((step === 'page_up' || step === 'page_down') && before !== null && after !== null) {
    $('page-editor').scrollTop += after - before;
  }
  revealCaret();
  if (extend) await select();
  else drawShade([]);
}

/** The caret's top on screen (pixels), or null when it is not drawn. */
function caretScreenTop() {
  const p = live.focus && live.focus.at && live.pages[live.focus.at.page];
  const caret = p && p.el.querySelector('.live-caret');
  return caret ? caret.getBoundingClientRect().top : null;
}

/** Ctrl+A: the whole document's text, from its start to its end. */
async function selectAll() {
  if (!live.pages.length) return;
  const ask = (step) => call('live_move', { pos: { run: 0, offset: 0 }, at: null, step, goal: null });
  const [start, end] = [await ask('doc_start'), await ask('doc_end')];
  if (start.kind !== 'live_caret' || end.kind !== 'live_caret' || !start.caret || !end.caret) return;
  live.anchor = start.caret;
  live.focus = end.caret;
  live.goal = null;
  drawCaret(end.caret.at);
  await select();
}

/** Copies the selected text, as plain text, one line per paragraph.
 * True when it was copied. */
async function copySelection() {
  const { anchor, focus } = live;
  if (!anchor || !focus) return false;
  if (anchor.pos.run === focus.pos.run && anchor.pos.offset === focus.pos.offset) return false;
  // The pages' own text has the words that are deleted as a tracked change.
  const [a, b] = await Promise.all([editPlace(anchor), editPlace(focus)]);
  let text = a && b && deletedBetween(a, b) ? selectedText(a, b) : null;
  if (text === null) {
    const r = await call('live_text', { from: anchor.pos, to: focus.pos });
    if (r.kind !== 'live_text') return false;
    text = r.text;
  }
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    toast('The text could not be copied. Try again, or copy it in the classic editor (View › Classic editor).');
    return false;
  }
}

/** Scrolls the caret onto the screen after a key moved it. */
function revealCaret() {
  const p = live.focus && live.focus.at && live.pages[live.focus.at.page];
  if (!p) return;
  bringIntoView(p.el.querySelector('.live-caret').getBoundingClientRect());
}

/** Scrolls a box (on screen) of a page into view, across too where the
 * pages are wider than the window. */
function bringIntoView(box, margin) {
  const editor = $('page-editor');
  const view = editor.getBoundingClientRect();
  editor.scrollTop += scrollToShow(box, view, margin);
  if (editor.scrollWidth <= editor.clientWidth) return;
  const across = ({ left, right }) => ({ top: left, bottom: right });
  editor.scrollLeft += scrollToShow(across(box), across(view));
}

// ---------------------------------------------------------------- typing

/** Types `key` (`kind` 'text') or removes ('back', 'delete') at the caret
 * on the pages. The edit goes into the classic editor's document at once;
 * the pages follow when laid out (a layout under way takes every key typed
 * meanwhile with it). Where the pages can't edit, hands over. */
async function typeOnPage(kind, key) {
  const edits = {
    text: () => (pageText.insert(key), true),
    tab: () => pageText.tab(false),
    untab: () => pageText.tab(true),
    back: () => pageText.remove(true),
    delete: () => pageText.remove(false),
    enter: () => pageText.split(),
    line: () => pageText.lineBreak(),
  };
  // Text from an input method can be more than one letter: if the pages
  // hand over, it goes in at the classic editor's cursor whole.
  const text = kind === 'text' || kind === 'tab';
  return editOnPage((caption) => (caption ? captionEdit(caption, text ? 'text' : kind, key) : edits[kind]()), text ? '' : key, text ? () => pageText.insert(key) : null);
}

/** Text that reached the pages' text box rather than as a key (part 4):
 * a key that types several letters or uses AltGr goes in at once; what an
 * input method composes stays in the box until it gives the letters. */
function onBeforeInput(e) {
  if (e.isComposing || e.inputType === 'insertCompositionText') return;
  e.preventDefault();
  const text = (e.inputType === 'insertText' || e.inputType === 'insertReplacementText') && e.data;
  if (text) typeText(text);
}

/** An input method gave its letters: they go in at the caret, and the box
 * is emptied for the next word. */
function onCompositionEnd(e) {
  const box = pageInput();
  box.classList.remove('composing');
  window.setTimeout(() => {
    box.value = '';
  }, 0);
  if (e.data) typeText(e.data);
}

/** Types `text` at the caret, after the keys before it. */
function typeText(text) {
  const cell = cellOf(live.focus);
  if (cell) {
    live.keys = live.keys.then(() => editCell(cell, text));
    return;
  }
  live.keys = live.keys.then(() => typeOnPage('text', text));
}

/** A key in a caption: its plain text changes as in the classic editor's
 * caption box (Enter does nothing there). False when the caption is no
 * longer plain text. */
function captionEdit(caption, kind, key) {
  const text = pageText.caption(caption.block);
  if (text === null) return false;
  const r = editPlainText(text, caption.anchor, caption.head, kind, key);
  if (!r) return true;
  if (r.text !== text) pageText.setCaption(caption.block, r.text);
  caption.anchor = r.caret;
  caption.head = r.caret;
  return true;
}

/** Formatting (Ctrl+B and the like, the Home tab's buttons, style, font
 * and size) with the pages on show: `command` runs on the classic
 * editor's document with the page selection selected there, after the
 * keys before it; the pages follow. */
async function formatOnPage(command) {
  await caughtUp();
  await editOnPage(
    (caption) => {
      if (caption) toast('A caption is plain text, so it takes no formatting.');
      else command();
      return true;
    },
    '',
    command,
  );
  if (live.mode === 'pages') focusPages();
}

/** Runs `edit` on the classic editor's document at the caret on the
 * pages; the pages follow. `edit` gets the caption being typed in, or
 * null for editor text. Where the pages can't edit (`edit` answers
 * false, or a promise of it), hands over to the classic editor at the caret, types `key` there
 * when it is a letter, and runs `there` when given. */
async function editOnPage(edit, key, there = null) {
  if (live.mode !== 'pages') return undefined;
  if (canvas.holds()) {
    toast('Click in a text frame first, or draw one with Frame › Text.');
    return undefined;
  }
  const handOver = async () => {
    await typeHere(key);
    if (there) there();
  };
  if (!live.follow && !(await editorTakesCaret())) return handOver();
  if (!(await edit(live.caption))) return handOver();
  live.follow = true;
  live.goal = null;
  drawShade([]);
  relayout();
  return undefined;
}

/** Ctrl+X: copies the selection and takes it out. */
async function cutSelection() {
  await caughtUp();
  const { anchor, focus } = live;
  if (!anchor || !focus || (anchor.pos.run === focus.pos.run && anchor.pos.offset === focus.pos.offset)) return;
  if (!(await copySelection())) return;
  await editOnPage((caption) => (caption ? captionEdit(caption, 'back') : pageText.remove(true)), '');
}

/** Ctrl+Z, or Ctrl+Y and Ctrl+Shift+Z (`again`): the last change to the
 * file, as in the classic editor; the caret goes where text was changed. */
async function undoOnPage(again) {
  await caughtUp();
  const done = again ? await redo(true) : await undo(true);
  if (!done || live.mode !== 'pages') return;
  if (done === 'aside') {
    // A table cell, the look or data: the caret stays.
    relayout();
    return;
  }
  live.caption = null;
  // A frame that was moved or drawn stays in use, with no caret.
  live.follow = !canvas.holds();
  live.goal = null;
  drawShade([]);
  relayout();
}

/** Where a caret on the pages is in the classic editor's text, or null. */
async function editPlace(c) {
  const r = await call('live_edit_place', { block: c.block, slot: c.slot, inlines: c.inlines, offset: c.offset });
  return r.kind === 'live_edit_place' && r.offset !== null && r.offset !== undefined ? { block: r.block, slot: r.slot, offset: r.offset } : null;
}

/** Selects in the classic editor what is selected on the pages, or
 * (part 3) takes both ends into `live.caption` when they are in the same
 * caption. False when either end is not in text the pages can edit. */
async function editorTakesCaret() {
  const { anchor, focus } = live;
  if (!focus) return false;
  const head = await editPlace(focus);
  const tail = anchor && anchor !== focus ? await editPlace(anchor) : head;
  // A click since then moved the caret: this key goes with the new place.
  if (live.focus !== focus) return editorTakesCaret();
  if (!head || !tail) return false;
  if (head.slot === 'caption' || tail.slot === 'caption') {
    if (head.slot !== tail.slot || head.block !== tail.block || pageText.caption(head.block) === null) return false;
    live.caption = { block: head.block, anchor: tail.offset, head: head.offset };
  } else {
    if (!pageText.select(tail, head)) return false;
    live.caption = null;
  }
  live.follow = true;
  return true;
}

/** Puts the caret (and the selection's start) where the classic editor's
 * selection is, on the pages as now laid out. When that text is not on
 * the pages (a line left empty), the caret stays where it was drawn. */
async function followEditor() {
  const c = live.caption;
  const inCaption = (offset) => ({ block: c.block, slot: 'caption', offset });
  const sel = c ? { anchor: inCaption(c.anchor), head: inCaption(c.head) } : pageText.selection();
  if (!sel) {
    // The edit left the cursor outside text the pages place (undo took
    // the caret into a table, say): keep the caret where it was drawn.
    live.follow = false;
    placeAgain();
    return;
  }
  const token = ++live.placeToken;
  live.placing = true;
  const same = sel.anchor.block === sel.head.block && JSON.stringify(sel.anchor.slot) === JSON.stringify(sel.head.slot) && sel.anchor.offset === sel.head.offset;
  const [h, a] = await Promise.all([call('live_place', sel.head), same ? null : call('live_place', sel.anchor)]);
  if (token === live.placeToken) live.placing = false;
  if (token !== live.placeToken || !live.follow) return;
  const head = h.kind === 'live_caret' ? h.caret : null;
  if (!head) return;
  live.focus = head;
  live.anchor = same ? head : (a && a.kind === 'live_caret' && a.caret) || head;
  drawCaret(head.at);
  revealCaret();
  if (live.anchor !== head) await select();
  else drawShade([]);
}

/** Waits until the pages show every key typed so far and the caret is on
 * them, so a key that moves the caret starts from the right place. */
async function caughtUp() {
  for (let i = 0; i < 500 && live.follow && (live.busy || live.again || live.placing); i += 1) {
    await new Promise((done) => window.setTimeout(done, 10));
  }
}

/** Hands over to the classic editor at the caret and types `key` there
 * when it is a letter (Enter, Backspace and the like only hand over). */
async function typeHere(key) {
  // After typing on the pages, the classic editor's cursor is already at
  // the caret.
  const at = live.follow ? null : live.focus;
  setEditorMode('classic');
  if (at) {
    const r = await call('live_edit_place', { block: at.block, slot: at.slot, inlines: at.inlines, offset: at.offset });
    if (r.kind === 'live_edit_place') editorCommands.placeCaret(r.block, r.offset, r.slot);
  }
  const view = editorView();
  if (view && [...key].length === 1) view.dispatch(view.state.tr.insertText(key).scrollIntoView());
  // Phase 10 part 5: a note over the classic editor with a button back.
  show($('back-to-pages'), true);
}

// ---------------------------------------------------------- table cells

/** A key with the caret in table cell `cell` (Phase 10 part 1). True when
 * the cell took it: Tab steps a cell, Enter a row, F2 edits what the cell
 * holds, a letter or Backspace starts it afresh, Delete empties it. */
function cellKey(e, cell) {
  const plain = !e.ctrlKey && !e.altKey && !e.metaKey;
  if (plain && (e.key === 'Tab' || e.key === 'Enter')) {
    e.preventDefault();
    queueKey(() => stepCell(cell, e.key, e.shiftKey));
    return true;
  }
  if (plain && e.key === 'F2') {
    e.preventDefault();
    live.keys = live.keys.then(() => editCell(cell, null));
    return true;
  }
  if (formatKey(e)) {
    e.preventDefault();
    toast('A table cell’s look (bold, colours, borders, alignment) is set in Tables & Calc.');
    return true;
  }
  if (!isTypingKey(e)) return false;
  e.preventDefault();
  const start = e.key === 'Backspace' ? '' : e.key;
  live.keys = live.keys.then(() => (e.key === 'Delete' ? clearCell(cell) : editCell(cell, start)));
  return true;
}

/** Waits until the pages show the last cell change and the caret is in
 * its cell again. */
async function cellsCaughtUp() {
  for (let i = 0; i < 500 && (live.busy || live.again || live.cellTarget); i += 1) {
    await new Promise((done) => window.setTimeout(done, 10));
  }
}

/** What Calc holds behind `cell`, or null (with a note) when the pages
 * can't change it: a column name, or a table no longer in Calc. */
async function cellInCalc(cell) {
  const info = await call('live_cell', { block: cell.block, row: cell.row, col: cell.col });
  if (info.kind !== 'live_cell') {
    toast(info.message || 'This cell can’t be changed here.', 'error');
    return null;
  }
  if (info.header) {
    toast(`Column names are changed in Tables & Calc (table ${info.table}), where the report’s uses of them change too.`);
    return null;
  }
  return info;
}

/** Opens the box over `cell` with `start` in it (null: what the cell
 * holds now). */
async function editCell(cell, start) {
  await cellsCaughtUp();
  const info = await cellInCalc(cell);
  if (!info || !(await placeCell(cell))) return;
  if (info.source) toast(`Table ${info.table} is filled by the pipeline ${info.source}, so Refresh All puts its values back.`);
  openCellBox(cell, info, start === null ? info.input : start);
}

/** A double-click on a figure of a pivot table shows the rows behind it, as
 * in Excel; typing, or Enter, still opens the box. False for other cells. */
async function rowsBehind(cell) {
  await cellsCaughtUp();
  const info = await call('live_cell', { block: cell.block, row: cell.row, col: cell.col });
  const figure = info.kind === 'live_cell' && info.source ? await pivotFigureAt(info.sheet, info.row, info.col) : null;
  if (!figure) return false;
  await showRowsBehind(figure, focusPages);
  return true;
}

/** Delete in a cell: empties it in Calc. */
async function clearCell(cell) {
  await cellsCaughtUp();
  const info = await cellInCalc(cell);
  if (info && info.input !== '') await commitCell({ cell, info }, '', cell);
}

/** Most cells that are not on the pages to step over at once. */
const MAX_CELL_STEPS = 300;

/** Tab or Enter outside the box: the caret goes to the next cell. */
async function stepCell(cell, key, shift) {
  const info = await call('live_cell', { block: cell.block, row: cell.row, col: cell.col });
  if (info.kind !== 'live_cell') return;
  let next = cellStep(cell, key, shift, info);
  if (next) {
    // The report may not show every cell of a pivot table (a closed group,
    // the compact form): on to the next one that it does.
    for (let i = 0; next && i < MAX_CELL_STEPS; i += 1) {
      if (await placeCell({ block: cell.block, ...next })) return;
      next = cellStep(next, key, shift, info);
    }
  } else if (addsRow(cell, key, shift, info)) await tableEdit(cell, info, 'row_below', { row: info.rows + 1, col: 0 });
}

/** Puts the caret at the start of `cell`'s text; the caret, or null when
 * that cell is not on the pages. */
async function placeCell(cell) {
  live.cellTarget = null;
  live.follow = false;
  const token = (live.placeToken += 1);
  const r = await call('live_place', { block: cell.block, slot: { cell: { row: cell.row, col: cell.col } }, offset: 0 });
  const hit = r.kind === 'live_caret' ? r.caret : null;
  if (token !== live.placeToken || !hit) return null;
  live.anchor = hit;
  live.focus = hit;
  live.goal = null;
  drawShade([]);
  drawCaret(hit.at);
  revealCaret();
  return hit;
}

/** The box over the cell at the caret, holding `value`. Keys typed in it
 * stay in it; Enter, Tab or leaving it puts its text into Calc. */
function openCellBox(cell, info, value) {
  closeCellBox();
  const editor = $('page-editor');
  const page = live.focus && live.focus.at && live.pages[live.focus.at.page];
  if (!page) return;
  const caret = page.el.querySelector('.live-caret');
  const outer = editor.getBoundingClientRect();
  const r = caret.getBoundingClientRect();
  const box = h('input', {
    class: 'page-cell-box',
    type: 'text',
    dir: 'auto',
    spellcheck: 'false',
    autocomplete: 'off',
    'aria-label': `Cell ${columnLetter(info.col)}${info.row} of table ${info.table}`,
  });
  box.value = value;
  box.style.left = `${Math.round(r.left - outer.left + editor.scrollLeft) - 3}px`;
  box.style.top = `${Math.round(r.top - outer.top + editor.scrollTop) - 3}px`;
  box.style.fontSize = `${Math.max(11, Math.round(r.height * 0.75))}px`;
  live.cellBox = { box, cell, info };
  box.addEventListener('keydown', (e) => {
    // The pages' own keys stay out of the box.
    e.stopPropagation();
    if (e.isComposing) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      closeCellBox();
      focusPages();
    } else if ((e.key === 'Enter' || e.key === 'Tab') && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      finishCell({ key: e.key, shift: e.shiftKey });
    }
  });
  box.addEventListener('paste', (e) => e.stopPropagation());
  box.addEventListener('blur', () => finishCell(null));
  editor.appendChild(box);
  box.focus({ preventScroll: true });
  box.setSelectionRange(box.value.length, box.value.length);
}

/** Closes the cell box without changing the cell. */
function closeCellBox() {
  const open = live.cellBox;
  live.cellBox = null;
  if (open) open.box.remove();
}

/** Puts the box's text into Calc; `step` (`{key, shift}`) moves the caret
 * on to the next cell, else it stays in this one. */
function finishCell(step) {
  const open = live.cellBox;
  if (!open) return;
  const value = open.box.value;
  closeCellBox();
  if (step) focusPages();
  // Left by a click elsewhere: the caret stays where the click put it.
  const next = step && cellStep(open.cell, step.key, step.shift, open.info);
  // Part 2: Tab in the last cell adds a row, and the caret goes into it.
  if (step && !next && addsRow(open.cell, step.key, step.shift, open.info)) {
    live.keys = live.keys.then(async () => {
      await commitCell(open, value, null);
      await tableEdit(open.cell, open.info, 'row_below', { row: open.info.rows + 1, col: 0 });
    });
    return;
  }
  const target = !step ? null : next ? { block: open.cell.block, ...next } : open.cell;
  live.keys = live.keys.then(() => commitCell(open, value, target));
}

/** Sets the cell to `value` in Calc (unless it holds that already); the
 * caret goes to `target` (when given) once the pages show the change. */
async function commitCell(open, value, target) {
  if (value === open.info.input) {
    if (target) await placeCell(target);
    return;
  }
  const r = await setCellFromPages(open.info.sheet, open.info.row, open.info.col, value);
  if (!r) {
    if (target) await placeCell(open.cell);
    return;
  }
  live.cellTarget = target;
  relayout();
}

// ---------------------------------------------------------- table rows and columns

/** Adds or deletes a row or column of the table at `cell` (`info`: its
 * live_cell answer) as one Calc step; the caret goes to `target` (else the
 * matching cell) once the pages show the change. */
async function tableEdit(cell, info, edit, target = null) {
  if (info.source) {
    toast(`Table ${info.table} is filled by the pipeline ${info.source}, so its rows and columns come from there (Data panel).`);
    return;
  }
  const from = editFrom(cell, edit, info);
  const r = await tableEditFromPages(info.table, edit, from.row, from.col);
  if (!r) return;
  live.cellTarget = { block: cell.block, ...(target || cellAfterEdit(from, edit, info)) };
  relayout();
}

/** Merges or splits the cells `area` of the table at `cell`, as one Calc
 * step; the caret stays in the first of them. */
async function mergeCells(cell, info, how, area) {
  const range = { top: info.row, left: info.col, bottom: info.row + area.rows - 1, right: info.col + area.cols - 1 };
  const r = await mergeFromPages(info.sheet, range, how);
  if (!r) return;
  live.cellTarget = { block: cell.block, row: area.row, col: area.col };
  relayout();
}

/** Closes the groups `closed` of a pivot table and opens the others: one
 * step to undo. Only the report's table changes, not the one in Calc. */
async function closeGroups(pivot, closed) {
  const r = await callInOrder('change_pivot', { pivot: pivot.view, closed });
  if (r.kind !== 'pivot_table') {
    toast(r.message, 'error');
    return;
  }
  live.cellTarget = null;
  relayout();
}

/** A right-click on the pages: on something underlined, its menu; in a
 * table cell, the cell menu. */
function onContextMenu(e) {
  if (!e.target.closest('.live-page')) return;
  e.preventDefault();
  const point = pointAt(e.clientX, e.clientY);
  if (!point) return;
  const { clientX: x, clientY: y } = e;
  if (textMenu(point, x, y)) return;
  live.keys = live.keys.then(async () => {
    await cellsCaughtUp();
    const hit = await caretAt(point);
    const cell = cellOf(hit);
    if (!cell) return;
    live.follow = false;
    live.placeToken += 1;
    live.anchor = hit;
    live.focus = hit;
    live.goal = null;
    drawShade([]);
    drawCaret(hit.at);
    const info = await call('live_cell', { block: cell.block, row: cell.row, col: cell.col });
    if (info.kind !== 'live_cell') return;
    const figure = info.source ? await pivotFigureAt(info.sheet, info.row, info.col) : null;
    cellMenu(cell, info, figure, x, y);
  });
}

/** The menu for `cell` at screen point (`x`, `y`); `figure` is the pivot
 * table's figure in it, if any. */
function cellMenu(cell, info, figure, x, y) {
  let menu = $('page-cell-menu');
  if (!menu) {
    menu = h('div', { id: 'page-cell-menu', class: 'context-menu hidden', role: 'menu', 'aria-label': 'Table cell' });
    document.body.append(menu);
  }
  const close = () => {
    show(menu, false);
    document.removeEventListener('mousedown', outside, true);
    document.removeEventListener('keydown', outside, true);
  };
  const outside = (ev) => {
    if (ev.type === 'keydown' ? ev.key === 'Escape' : !menu.contains(ev.target)) {
      close();
      if (ev.type === 'keydown') focusPages();
    }
  };
  const item = (label, run, extra = {}) =>
    h(
      'button',
      {
        class: 'menu-item',
        type: 'button',
        role: extra.checked === undefined ? 'menuitem' : 'menuitemradio',
        'aria-checked': extra.checked === undefined ? null : String(extra.checked),
        disabled: extra.disabled || null,
        title: extra.title || null,
        onclick: () => {
          close();
          focusPages();
          run();
        },
      },
      extra.checked === undefined ? label : `${extra.checked ? '✓ ' : '\u2003'}${label}`,
    );
  const fromPipeline = info.source ? `Filled by the pipeline ${info.source}: its rows and columns come from there.` : null;
  const edits = cellMenuEdits(cell).map((pair) =>
    pair
      ? item(pair[1], () => (pair[0] === 'delete_column' ? deleteColumn(cell, info) : (live.keys = live.keys.then(() => tableEdit(cell, info, pair[0])))), {
          disabled: Boolean(fromPipeline) || (pair[0] === 'delete_column' && info.columns < 2),
          title: fromPipeline,
        })
      : h('div', { class: 'menu-sep', role: 'separator' }),
  );
  const merging = cellMenuMerges(cell, info).map(([how, label, area]) =>
    item(label, () => (live.keys = live.keys.then(() => mergeCells(cell, info, how, area))), {
      disabled: Boolean(fromPipeline),
      title: fromPipeline || (how === 'merge' ? 'The merged cell keeps the text of the first' : null),
    }),
  );
  const groups = pivotGroupItems(info.pivot).map(([label, closed]) => item(label, () => (live.keys = live.keys.then(() => closeGroups(info.pivot, closed)))));
  const current = editorCommands.tableLook(cell.block);
  const choices = (key, options) => options.map(([value, label]) => item(label, () => setTableLook(cell, { [key]: value }), { checked: current?.[key] === value }));
  const behind = figure ? item('Show the rows behind this figure', () => showRowsBehind(figure, focusPages)) : null;
  fill(
    menu,
    behind ? [behind, h('div', { class: 'menu-sep', role: 'separator' })] : null,
    groups.length ? [groups, h('div', { class: 'menu-sep', role: 'separator' })] : null,
    edits,
    h('div', { class: 'menu-sep', role: 'separator' }),
    merging.length ? [merging, h('div', { class: 'menu-sep', role: 'separator' })] : null,
    choices('layout', TABLE_LAYOUTS),
    h('div', { class: 'menu-sep', role: 'separator' }),
    choices('lines', TABLE_LINES),
    h('div', { class: 'menu-sep', role: 'separator' }),
    item(`Open ${info.table} in Calc`, () => emit('open-table', { name: info.table, back: cell.block })),
  );
  show(menu, true);
  menu.style.left = `${Math.max(0, Math.min(x, window.innerWidth - menu.offsetWidth - 4))}px`;
  menu.style.top = `${Math.max(0, Math.min(y, window.innerHeight - menu.offsetHeight - 4))}px`;
  const first = menu.querySelector('button:not([disabled])');
  if (first) first.focus();
  document.addEventListener('mousedown', outside, true);
  document.addEventListener('keydown', outside, true);
}

/** Delete column, after a word on what uses it. */
function deleteColumn(cell, info) {
  const name = info.header ? info.input : null;
  dialog(
    'Delete column',
    `The column${name ? ` ${name}` : ''} goes from table ${info.table}, in Tables & Calc too. Formulas, charts and values in the report that use it by name show as broken; Ctrl+Z brings it back.`,
    [],
    'Delete',
    async () => {
      live.keys = live.keys.then(() => tableEdit(cell, info, 'delete_column'));
      focusPages();
      return true;
    },
    true,
  );
}

/** The table's layout or lines, set from the cell menu: a change to the report. */
function setTableLook(cell, change) {
  live.keys = live.keys.then(async () => {
    const was = editorCommands.tableLook(cell.block);
    if (!was || Object.entries(change).every(([key, value]) => was[key] === value)) return;
    editorCommands.tableLook(cell.block, change);
    live.cellTarget = cell;
    relayout();
  });
}

// ---------------------------------------------------------- inserts

/** An insert from the ribbon (`kind`: 'block', 'inline' or 'selection',
 * see `setInsertRunner`) goes in at the caret on the pages: the classic
 * editor's cursor (or selection) is put there first. A block goes after
 * the block the caret is in, a table's cell or caption included; a value,
 * inline equation or link needs the caret in text. */
function insertAtCaret(command, kind) {
  if (live.mode !== 'pages' || !live.focus) return command();
  live.keys = live.keys.then(async () => {
    await caughtUp();
    await cellsCaughtUp();
    if (!live.focus) return;
    const inCell = Boolean(cellOf(live.focus));
    let inText = !inCell && (await editorTakesCaret());
    // A caption is not the classic editor's text.
    if (inText && live.caption) inText = false;
    live.caption = null;
    if (!inText) {
      if (kind !== 'block') {
        live.follow = false;
        toast(inCell ? 'A table cell holds Calc’s text. Put the caret in the report’s text for this.' : 'Put the caret in text on the pages for this.');
        return;
      }
      if (!editorCommands.goToBlock(live.focus.block)) return;
    }
    command();
    live.follow = true;
    live.goal = null;
    drawShade([]);
    relayout();
    // A link asks for its address in a box of its own.
    if (kind !== 'selection') focusPages();
  });
  return undefined;
}

/** Where an insert's popover opens: at the caret on the pages. */
function insertRect() {
  if (live.mode !== 'pages' || !live.focus || !live.focus.at) return null;
  const p = live.pages[live.focus.at.page];
  const caret = p && p.el.querySelector('.live-caret');
  if (!caret || caret.classList.contains('hidden')) return null;
  const r = caret.getBoundingClientRect();
  return { left: r.left, right: r.right, top: r.top, bottom: r.bottom };
}

/** A double-click in a table cell edits what it holds. */
function onDoubleClick(e) {
  if (!e.target.closest('.live-page')) return;
  const point = pointAt(e.clientX, e.clientY);
  live.keys = live.keys.then(async () => {
    // The second click's caret may still be on its way, and put in place
    // only once the page's pictures are known.
    await live.landing;
    await live.click;
    if (point && (await runningAt(point))) return;
    const cell = cellOf(live.focus);
    if (cell) {
      if (!(await rowsBehind(cell))) await editCell(cell, null);
      return;
    }
    if (point) await editItemAt(point, { left: e.clientX, right: e.clientX, top: e.clientY, bottom: e.clientY });
  });
}

/** Phase 10 part 5: a double-click on a display equation, or on an inline
 * equation, a value, a footnote mark or a link in the text, opens that
 * thing's own editor (as a click does in the classic editor). True when
 * one opened. */
async function editItemAt(point, rect) {
  const eq = equationAt(await figuresOn(point.page), point, figureColumn);
  if (eq) {
    return openEquation(eq.block, rect);
  }
  const focus = live.focus;
  if (!focus || !focus.at || !(await editorTakesCaret())) return false;
  if (live.caption) {
    live.caption = null;
    return false;
  }
  // Which side of the caret the click was on, in points (the editor reads
  // it the other way round in right-to-left text).
  if (!openItemAtCursor(point.x - focus.at.x)) return false;
  return true;
}

// ---------------------------------------------------------- headers and footers

/** The section (`{ id, master_page, title }`) that block `id` is in. */
function sectionOfBlock(id) {
  const view = editorView();
  if (!view || !id) return null;
  let found = null;
  view.state.doc.forEach((sec) => {
    if (found) return;
    sec.forEach((b) => {
      if (!found && b.attrs.id === id) found = sec.attrs;
    });
  });
  return found;
}

/** The section on page `page`: the clicked caret's, else that of the
 * first text on this page or the next few (a page of generated lists
 * comes before its section's own text). */
async function sectionOfPage(page) {
  const free = canvas.section(page);
  if (free) return free;
  if (live.focus && live.focus.at && live.focus.at.page === page) {
    const sec = sectionOfBlock(live.focus.block);
    if (sec) return sec;
  }
  for (let p = page; p < Math.min(live.pages.length, page + 5); p += 1) {
    const hit = await caretAt({ page: p, x: 0, y: 0 });
    if (hit && hit.at && hit.at.page === p) {
      const sec = sectionOfBlock(hit.block);
      if (sec) return sec;
    }
  }
  return null;
}

/** A double-click at `point`: in the top or bottom margin, opens that
 * page's header or footer for editing. True when it did. */
async function runningAt(point) {
  const page = live.pages[point.page];
  // A free-layout page has no header or footer.
  if (!page || canvas.section(point.page)) return false;
  const looks = (store.state && store.state.page_looks) || {};
  // Every Master Page's margins are tried first, so a click in the text
  // area needs no lookup.
  const near = Object.values(looks).some((l) => marginAt(point.y, page.h, l.margins));
  if (!near) return false;
  const sec = await sectionOfPage(point.page);
  const look = sec && looks[sec.master_page];
  const part = look && marginAt(point.y, page.h, look.margins);
  if (!part) return false;
  await openRunning(point.page, sec, look, part);
  return true;
}

/** Opens the box for the header or footer (`part`) that page `page` shows:
 * `sec` is the section on it, `look` that section's Master Page. */
async function openRunning(page, sec, look, part) {
  const before = look.first_page && page > 0 ? await sectionOfPage(page - 1) : null;
  const pages = runningPages(look, page + 1, !before || before.id !== sec.id);
  openRunningBox(page, sec.master_page, look, part, pages);
}

/** Phase 13: what the Insert tab's Header and footer button asks of the
 * pages. */
export const pagesRunning = {
  /** Opens the header or footer (`part`) of the page on show, as a
   * double-click in its margin does. */
  open(part) {
    if (live.final) {
      toast('The final text can only be read. Click Show the changes first.');
      return;
    }
    if (live.mode !== 'pages') setEditorMode('pages');
    focusPages();
    live.keys = live.keys.then(async () => {
      await caughtUp();
      const page = pagesView.shown();
      // An empty page has no text to tell its section by: the cursor's then.
      const sec = live.pages[page] && ((await sectionOfPage(page)) || sectionOfBlock(editorCommands.currentBlockId()));
      const look = sec && store.state?.page_looks?.[sec.master_page];
      if (!look) {
        toast('The pages are still being laid out. Try again in a moment.');
        return;
      }
      if (canvas.section(page)) {
        toast('A free-layout page has no header or footer. Go to an ordinary page first.');
        return;
      }
      await openRunning(page, sec, look, part);
      bringIntoView(live.running.box.getBoundingClientRect());
    });
  },
};

/** Which pages a header or footer box is for, in words; null when the
 * Master Page has the same on all. */
function pagesInWords(look, pages) {
  if (pages === 'first') return 'first page of each section';
  if (pages === 'even') return 'even pages';
  if (look.even_pages) return 'odd pages';
  return look.first_page ? 'pages after the first' : null;
}

/** The box for a page's header or footer: its three slots (start, centre,
 * end) as text with fields such as `{page}`, buttons that put a field, the
 * date or a picture in, and Done and Cancel. It changes the Master Page's
 * header or footer of `pages` ('first', 'even' or 'other'), so every
 * section on it shows the change. */
function openRunningBox(pageIndex, master, look, part, pages) {
  closeRunningBox();
  const editor = $('page-editor');
  const page = live.pages[pageIndex];
  const before = runningOf(look, part, pages);
  // The pictures its slots show, as `{picture 1}` and so on.
  const pictures = [];
  const name = part === 'header' ? 'Header' : 'Footer';
  const inputs = ['start', 'center', 'end'].map((slot) => {
    const input = h('input', {
      class: 'page-running-slot',
      type: 'text',
      dir: 'auto',
      spellcheck: 'false',
      autocomplete: 'off',
      'data-slot': slot,
      'aria-label': `${name} ${slot === 'center' ? 'centre' : slot}`,
    });
    input.value = runningToText(before[slot], pictures);
    return input;
  });
  let last = inputs[0];
  const putIn = (token) => {
    const start = last.selectionStart ?? last.value.length;
    const end = last.selectionEnd ?? start;
    last.setRangeText(token, start, end, 'end');
    last.focus({ preventScroll: true });
  };
  const fieldButtons = RUNNING_FIELDS.map(([, token, label]) => {
    const b = h('button', { type: 'button', class: 'btn-subtle btn-xs', title: `Puts ${token} in: the PDF prints the ${label.toLowerCase()} there` }, label);
    // Keep the keyboard in the slot it was in.
    b.addEventListener('mousedown', (ev) => ev.preventDefault());
    b.addEventListener('click', () => putIn(token));
    return b;
  });
  const dates = h(
    'select',
    { class: 'mini-select', 'aria-label': 'Insert the date', title: 'Puts the date in: the PDF prints the day it is made' },
    h('option', { value: '' }, 'Date…'),
    dateChoices(new Date()).map(([token, shown]) => h('option', { value: token }, shown)),
  );
  dates.addEventListener('change', () => {
    if (dates.value) putIn(dates.value);
    dates.value = '';
  });
  // The pictures' heights, one box each.
  const heights = h('div', { class: 'page-running-foot' });
  const drawHeights = () =>
    fill(
      heights,
      pictures.map((p, i) => {
        const input = h('input', { type: 'number', min: PICTURE_MM.min, max: PICTURE_MM.max, value: p.height_mm, 'aria-label': `Height of picture ${i + 1} in millimetres` });
        input.addEventListener('input', () => {
          const mm = Math.round(Number(input.value));
          if (mm >= PICTURE_MM.min && mm <= PICTURE_MM.max) p.height_mm = mm;
        });
        return h('label', {}, `Picture ${i + 1}: `, input, ' mm tall');
      }),
    );
  drawHeights();
  const addPicture = h('button', { type: 'button', class: 'btn-subtle btn-xs', title: 'Puts in a picture from a file, such as a logo' }, 'Picture…');
  addPicture.addEventListener('mousedown', (ev) => ev.preventDefault());
  addPicture.addEventListener('click', async () => {
    const r = await pickPicture();
    if (!r || live.running !== open) return;
    putIn(`{picture ${pictures.push({ asset: r.asset, height_mm: PICTURE_MM.usual })}}`);
    drawHeights();
    place();
  });
  const done = h('button', { type: 'button', class: 'btn-primary' }, 'Done');
  const cancel = h('button', { type: 'button', class: 'btn-subtle' }, 'Cancel');
  const box = h(
    'div',
    { class: 'page-running-box', role: 'dialog', 'aria-label': `${name} of ${look.label}` },
    h('div', { class: 'page-running-head' }, h('strong', {}, [name, look.label, pagesInWords(look, pages)].filter(Boolean).join(' · ')), h('span', { class: 'muted' }, ` Every section on this master page shows it.`)),
    h(
      'div',
      { class: 'page-running-slots' },
      ...inputs.map((input, i) => h('label', {}, h('span', { class: 'muted' }, ['Start', 'Centre', 'End'][i]), input)),
    ),
    h('div', { class: 'page-running-foot' }, h('span', { class: 'muted' }, 'Insert:'), ...fieldButtons, dates, addPicture, h('span', { class: 'page-running-gap' }), cancel, done),
    heights,
  );
  const finish = (keep) => {
    if (live.running !== open) return;
    const after = keep ? Object.fromEntries(inputs.map((input) => [input.dataset.slot, textToRunning(input.value, pictures)])) : null;
    closeRunningBox();
    focusPages();
    if (after && !sameRunning(after, before)) {
      live.keys = live.keys.then(() => setRunning(master, part, pages, after));
    }
  };
  for (const input of inputs) {
    input.addEventListener('focus', () => {
      last = input;
    });
  }
  box.addEventListener('keydown', (ev) => {
    // The pages' own keys stay out of the box.
    ev.stopPropagation();
    if (ev.isComposing) return;
    if (ev.key === 'Escape') {
      ev.preventDefault();
      finish(false);
    } else if (ev.key === 'Enter' && ev.target.tagName === 'INPUT') {
      ev.preventDefault();
      finish(true);
    }
  });
  box.addEventListener('paste', (ev) => ev.stopPropagation());
  done.addEventListener('click', () => finish(true));
  cancel.addEventListener('click', () => finish(false));
  // A click elsewhere keeps what was typed, as leaving a cell does.
  const outside = (ev) => {
    if (!box.contains(ev.target)) finish(true);
  };
  const open = { box, outside };
  live.running = open;
  document.addEventListener('mousedown', outside, true);
  editor.appendChild(box);
  const outer = editor.getBoundingClientRect();
  const r = page.el.getBoundingClientRect();
  const left = r.left - outer.left + editor.scrollLeft;
  const top = r.top - outer.top + editor.scrollTop;
  box.style.left = `${Math.round(left + 8)}px`;
  box.style.width = `${Math.round(Math.max(320, r.width - 16))}px`;
  const place = () => {
    box.style.top = part === 'header' ? `${Math.round(top + 6)}px` : `${Math.round(top + r.height - box.offsetHeight - 6)}px`;
  };
  place();
  const slot = before.center.length > 0 && before.start.length === 0 ? inputs[1] : inputs[0];
  slot.focus({ preventScroll: true });
  slot.setSelectionRange(slot.value.length, slot.value.length);
}

/** Closes the header or footer box without changing anything. */
function closeRunningBox() {
  const open = live.running;
  live.running = null;
  if (!open) return;
  document.removeEventListener('mousedown', open.outside, true);
  open.box.remove();
}

/** Sets Master Page `master`'s header or footer (`part`) on `pages` to
 * `running`; the pages and the classic editor's sheets follow. */
async function setRunning(master, part, pages, running) {
  const r = await callInOrder('set_running', { master_page: master, part, pages, running });
  if (r.kind === 'document') {
    setState(r.state);
    emit('theme-changed');
    return;
  }
  toast(r.kind === 'error' ? r.message : 'The header or footer could not be changed.', 'error');
}

// ---------------------------------------------------------- pictures and charts

/** The pictures and charts on page `page` (asked for once per layout of
 * the page). */
async function figuresOn(page) {
  if (live.figures.has(page)) return live.figures.get(page);
  const r = await call('live_figures', { pages: [page] });
  const list = r.kind === 'live_figures' ? r.figures : [];
  // A page laid out again meanwhile asks again next time.
  if (live.pages[page] && !live.pages[page].stale) live.figures.set(page, list);
  return list;
}

/** Selects a picture or chart on the pages (null drops the selection):
 * a frame with handles round it, and no caret. */
function selectFigure(figure) {
  if (!figure && !live.figure) return;
  live.drag = null;
  if (figure) {
    clearCaret();
    live.caption = null;
  }
  live.figure = figure;
  drawFigure();
  emit('selection-changed');
}

const HANDLES = ['nw', 'ne', 'sw', 'se', 'w', 'e'];

function drawFigure(box = live.figure) {
  for (const el of document.querySelectorAll('#live-pages .live-figure')) el.remove();
  const p = box && live.pages[box.page];
  if (!p) return;
  const info = editorCommands.figure(box.block);
  const what = info && info.kind === 'chart' ? 'Chart' : 'Picture';
  const frame = h(
    'div',
    { class: 'live-figure', title: `${what}: drag a handle to resize, Delete removes it` },
    HANDLES.map((handle) => h('div', { class: `live-fig-handle h-${handle}`, 'data-handle': handle, 'aria-hidden': 'true' })),
    h('div', { class: 'live-fig-size hidden' }),
    info && placeButtons(box.block, what, info.place),
  );
  Object.assign(frame.style, shadeStyle(box, scale()));
  p.el.append(frame);
}

/** The buttons over a selected figure that place it across its column. */
function placeButtons(block, what, place) {
  return h(
    'div',
    { class: 'live-fig-place', role: 'group', 'aria-label': `${what} place` },
    PLACES.map(([value, label]) => {
      const b = h('button', { type: 'button', class: 'btn-subtle btn-xs', 'aria-pressed': String(value === place), title: `${what} at the ${label.toLowerCase()} of the column` }, label);
      // The pages' own mouse handling would drop the selection.
      b.addEventListener('mousedown', (ev) => {
        ev.preventDefault();
        ev.stopPropagation();
      });
      b.addEventListener('click', () => changeFigure(block, { place: value }));
      return b;
    }),
  );
}

/** Runs `change` on the report after the keys before it (it answers false
 * when it changed nothing); the pages follow. */
function changeReport(change) {
  live.keys = live.keys.then(async () => {
    await caughtUp();
    if ((await change()) === false) return;
    relayout();
  });
}

/** Changes a figure's width or place in the report, as one undo step. */
function changeFigure(block, change) {
  changeReport(() => {
    editorCommands.figure(block, change);
  });
}

/** Takes a table, picture or chart out of the report. */
function removeBlock(block) {
  selectFigure(null);
  changeReport(() => blockMoves.remove(block));
  focusPages();
}

/** After the pages changed: finds the selected figure again on its page
 * or the ones beside it, or drops the selection. */
async function refreshFigure() {
  const f = live.figure;
  if (!f) return;
  const pages = [f.page, f.page + 1, f.page - 1].filter((i) => i >= 0 && i < live.pages.length);
  for (const page of pages) {
    const found = (await figuresOn(page)).find((g) => g.block === f.block);
    if (live.figure !== f) return;
    if (found) {
      live.figure = found;
      drawFigure();
      return;
    }
  }
  selectFigure(null);
}

function startResize(handle, clientX) {
  const f = live.figure;
  const info = editorCommands.figure(f.block);
  live.drag = { handle, x: clientX, from: f, place: info && info.place, width: f.right - f.left, height: f.bottom - f.top, to: f };
}

/** How much of its column figure `f` fills, in percent: a turned picture
 * before it is turned, and with its border, as its width setting counts.
 * `scaled`: were it that many times as large. */
function shownPercent(f, scaled = 1) {
  const line = (editorCommands.picture(f.block)?.border?.width || 0) * (72 / 254);
  const width = f.own ? f.own[0] : f.right - f.left;
  return widthPercent((width + line) * scaled, figureColumn(f.block));
}

/** Shows the frame at the width a handle is dragged to (the picture
 * itself changes once the handle is let go). */
function dragResize(clientX) {
  const d = live.drag;
  const width = draggedWidth(d.width, d.handle, (clientX - d.x) / scale(), d.place);
  const height = (d.height * width) / d.width;
  d.to = { ...d.from, ...resizedEdges(d.from, d.place, width), bottom: d.from.top + height };
  const frame = document.querySelector('#live-pages .live-figure');
  if (!frame) return;
  Object.assign(frame.style, shadeStyle(d.to, scale()));
  const size = frame.querySelector('.live-fig-size');
  size.textContent = `${shownPercent(d.from, width / d.width)}% of the column`;
  show(size, true);
}

/** The column width (points) a figure's width is reckoned against. */
function figureColumn(block) {
  const own = canvas.width(block);
  if (own) return own;
  const sec = sectionOfBlock(block);
  const looks = (store.state && store.state.page_looks) || {};
  return columnWidthPt(sec && looks[sec.master_page]);
}

/** A handle let go: the picture's width (or the chart's preset) changes
 * in the report, as one undo step. */
function endResize() {
  const d = live.drag;
  live.drag = null;
  const width = d.to.right - d.to.left;
  if (Math.abs(width - d.width) < 1) {
    drawFigure();
    return;
  }
  const info = editorCommands.figure(d.from.block);
  if (!info) return;
  const percent = shownPercent(d.from, width / d.width);
  const next = info.kind === 'chart' ? chartWidthFor(percent, info.width) : percent;
  if (next === info.width) {
    drawFigure();
    if (info.kind === 'chart') toast('A chart is half or full width: drag past three quarters of the column for full width.');
    return;
  }
  changeFigure(d.from.block, { width: next });
}

/** A key while a picture or chart is selected: Delete or Backspace
 * removes it, arrows step past it (Up and Left above, Down and Right
 * below), Escape lets it go; other typing keys do nothing. Undo, copy and
 * the like carry on as usual. True when the key was handled. */
function figureKey(e) {
  const f = live.figure;
  if (e.key === 'Escape') {
    e.preventDefault();
    selectFigure(null);
    return true;
  }
  if (e.key === 'Delete' || e.key === 'Backspace') {
    e.preventDefault();
    removeBlock(f.block);
    return true;
  }
  const after = { ArrowDown: true, ArrowRight: true, ArrowUp: false, ArrowLeft: false }[e.key];
  if (after !== undefined && !e.ctrlKey && !e.altKey && !e.metaKey) {
    e.preventDefault();
    selectFigure(null);
    queueKey(async () => {
      const y = after ? f.bottom + 6 : f.top - 6;
      const hit = await caretAt({ page: f.page, x: (f.left + f.right) / 2, y });
      if (!hit) return;
      live.anchor = hit;
      live.focus = hit;
      live.goal = null;
      drawCaret(hit.at);
      revealCaret();
    });
    return true;
  }
  if (undoKey(e) || isCopyKey(e) || e.ctrlKey || e.metaKey || e.altKey) {
    selectFigure(null);
    return false;
  }
  if (isTypingKey(e)) {
    e.preventDefault();
    return true;
  }
  return false;
}

// ---------------------------------------------------------- find and replace

/** Draws `marks` (answers of `live_marks`) in every page's `layer`, each
 * with the class `look(mark)` gives. */
function drawMarks(layer, marks, look) {
  const byPage = new Map();
  for (const m of marks) {
    if (!byPage.has(m.at.page)) byPage.set(m.at.page, []);
    byPage.get(m.at.page).push(m);
  }
  live.pages.forEach((p, i) => {
    const host = p.el.querySelector(layer);
    const list = byPage.get(i) || [];
    if (!list.length && !host.firstChild) return;
    fill(
      host,
      list.map((m) => {
        const box = h('div', { class: look(m) });
        Object.assign(box.style, shadeStyle(m.at, scale()));
        return box;
      }),
    );
  });
}

/** Draws the matches' boxes, the current one stronger. */
function drawFound() {
  drawMarks('.live-marks', live.found.marks, (m) => (m.mark === live.found.current ? 'live-mark found-now' : 'live-mark'));
}

/** Asks where the matches are on the pages as now laid out. */
async function markFound() {
  const { places } = live.found;
  const r = places.length ? await call('live_marks', { places }) : { kind: 'live_marks', marks: [] };
  if (r.kind !== 'live_marks' || live.found.places !== places) return;
  live.found.marks = r.marks;
  drawFound();
  if (!live.found.go) return;
  const now = document.querySelector('#live-pages .live-mark.found-now');
  if (!now) return;
  live.found.go = false;
  // Not right at the edge, where the find bar could cover it.
  bringIntoView(now.getBoundingClientRect(), $('page-editor').clientHeight / 4);
}

/** Puts the caret and the selection on a match, so typing goes on there
 * once the find bar closes. A footnote's text is not typed in on the
 * pages: it is only marked, and nothing stays selected. */
function selectFound(place) {
  if (place.footnote !== undefined) {
    live.anchor = live.focus;
    drawShade([]);
    return;
  }
  live.keys = live.keys.then(async () => {
    await caughtUp();
    if (live.mode !== 'pages') return;
    const end = (offset) => ({ block: place.block, slot: place.slot, offset });
    if (place.slot === 'caption') {
      if (pageText.caption(place.block) === null) return;
      live.caption = { block: place.block, anchor: place.start, head: place.end };
    } else {
      if (!pageText.select(end(place.start), end(place.end))) return;
      live.caption = null;
    }
    selectFigure(null);
    live.follow = true;
    live.goal = null;
    followEditor();
  });
}

/** Phase 11: what the find bar and the status bar ask of the pages. */
export const pagesFind = {
  /** Marks `places` (matches of `find`), the `current` one stronger; `go`
   * selects that one and brings it on screen. */
  mark(places, current, go) {
    live.found = { places, current, marks: places.length ? live.found.marks : [], go };
    if (go && places[current]) selectFound(places[current]);
    // A layout under way marks them on the new pages when it is done.
    if (!places.length) drawFound();
    else if (!live.busy) markFound();
  },
  /** Where the caret (or the selection's start) is, as a position in the
   * classic editor: a search goes on from there. */
  async start() {
    await caughtUp();
    if (!live.focus) return 0;
    if (!live.follow && !(await editorTakesCaret())) live.caption = null;
    else if (!live.caption) return reportFind.start();
    // In a caption or a table cell: from its block on.
    const [block] = reportFind.spots([{ block: live.focus.block, slot: 'caption' }]);
    return block ? block.from : 0;
  },
  /** The report's text was replaced: the pages follow at once. */
  changed() {
    if (live.mode !== 'pages') return;
    live.follow = false;
    window.clearTimeout(live.timer);
    relayout();
  },
  /** The selected text, '' for none, a line for each paragraph. */
  async selected() {
    const { anchor, focus } = live;
    if (!anchor || !focus || !live.shade.length) return '';
    const [a, b] = await Promise.all([editPlace(anchor), editPlace(focus)]);
    const text = a && b && a.slot !== 'caption' && b.slot !== 'caption' ? selectedText(a, b) : null;
    if (text !== null) return text;
    const r = await call('live_text', { from: anchor.pos, to: focus.pos });
    return r.kind === 'live_text' ? r.text : '';
  },
};

/** Phase 11 part 5: what `proofing.js` asks of the pages. */
export const pagesProof = {
  /** The pages on or near the screen (0-based). */
  pages: () => [...live.visible].filter((i) => live.pages[i]).sort((a, b) => a - b),
  /** Where letters were just typed on the pages, or null. */
  typedAt: () => (live.follow ? reportProof.typedAt() : null),
  /** Underlines `marks`, in place of those before; `look(mark)` gives the
   * class. */
  draw(marks, look) {
    live.proof = { marks, look };
    drawMarks('.live-proofs', marks, look);
  },
};

/** Phase TC: what `comments.js` asks of the pages. */
export const pagesComments = {
  /** Colours `marks` (`{ at }`, a box on a page), in place of those before;
   * `look(mark)` gives the class. */
  draw(marks, look) {
    live.comments = { marks, look };
    drawMarks('.live-comments', marks, look);
  },
  /** How far down the scrolled pages `y` (points) on a page is, in CSS
   * pixels; null for a page that is not there. */
  top(page, y) {
    const p = live.pages[page];
    if (!p) return null;
    const host = $('page-editor');
    return p.el.getBoundingClientRect().top - host.getBoundingClientRect().top + host.scrollTop + y * scale();
  },
  /** The picture, chart, caption or table that is selected or has the caret,
   * as its block's id: all of it is commented on. Null in other text. */
  block: () => (live.mode === 'pages' ? (live.figure?.block ?? live.caption?.block ?? cellOf(live.focus)?.block ?? null) : null),
  /** The point `{ page, x, y }` (points) at a place on screen, or null. */
  point: (clientX, clientY) => pointAt(clientX, clientY),
  /** Brings a box on a page on screen. */
  show({ page, left, right, top, bottom }) {
    const sheet = live.pages[page]?.el.getBoundingClientRect();
    if (!sheet) return;
    const s = scale();
    bringIntoView({ left: sheet.left + left * s, right: sheet.left + right * s, top: sheet.top + top * s, bottom: sheet.top + bottom * s }, $('page-editor').clientHeight / 4);
  },
};

/** Phase 11 part 6: what `quickedit.js` and `savedtext.js` ask of the
 * pages. */
export const pagesText = {
  /** Runs `read` on the classic editor's document with what is selected on
   * the pages selected in it, after the keys before it, and gives its
   * answer; null when that is not in text the pages can edit. Nothing
   * changes. */
  async read(read) {
    if (live.mode !== 'pages') return read();
    let answer = null;
    live.keys = live.keys.then(async () => {
      await caughtUp();
      if (live.follow || (await editorTakesCaret())) answer = live.caption ? null : read();
    });
    await live.keys;
    return answer;
  },
  /** The section of the caret on the pages; null in the classic editor or
   * with no caret there. */
  section: () => (live.mode === 'pages' && live.focus ? sectionOfBlock(live.focus.block) : null),
  /** Whether the caret is in a table cell on the pages: Calc's text. */
  inCell: () => live.mode === 'pages' && Boolean(cellOf(live.focus)),
};

/** Phase 13: what the ribbon's Table, Picture and Chart tabs ask of the
 * pages (`blocktabs.js`). */
export const pagesBlock = {
  /** The table the caret is in (`cell`: its cell), or the picture or chart
   * selected (`shown`: its width in percent of the column): `{ kind: 'table'
   * | 'image' | 'chart', block, cell, shown }`, or null. */
  selected() {
    if (live.final) return null;
    if (live.figure) {
      const info = editorCommands.figure(live.figure.block);
      return info && { kind: info.kind, block: live.figure.block, shown: shownPercent(live.figure) };
    }
    const cell = cellOf(live.focus);
    return cell ? { kind: 'table', block: cell.block, cell } : canvas.figure();
  },
  /** Where picture `block` is on the pages (`FigureBox`), or null. */
  async boxOf(block) {
    const [box] = await pagesCanvas.boxes([block]);
    return box || null;
  },
  /** How much of its column the figure at `box` fills, in percent. */
  shown: (box) => shownPercent(box),
  /** The block with the caret, or null. */
  caret: () => (live.final || live.figure ? null : (live.focus?.block ?? null)),
  /** Whether the pages, and with them the caret, are still following a change. */
  moving: () => live.busy || live.again || live.placing || Boolean(live.cellTarget),
  /** Makes the change called `name` (`cellChanges` in `pagemath.js`) at the
   * table cell with the caret, as its right-click menu does. */
  changeCell(name) {
    // A cell box still open puts its text into Calc first.
    focusPages();
    live.keys = live.keys.then(async () => {
      await caughtUp();
      await cellsCaughtUp();
      const cell = cellOf(live.focus);
      const info = cell && (await call('live_cell', { block: cell.block, row: cell.row, col: cell.col }));
      if (!info || info.kind !== 'live_cell' || !cellChanges(cell, info).includes(name)) return undefined;
      if (name === 'delete_column') return deleteColumn(cell, info);
      const merge = cellMerges(cell, info)[name];
      return merge ? mergeCells(cell, info, merge[0], merge[2]) : tableEdit(cell, info, name);
    });
  },
  /** Sets the layout or lines of the table with the caret. */
  tableLook(change) {
    focusPages();
    const cell = cellOf(live.focus);
    if (cell) setTableLook(cell, change);
  },
  change: changeReport,
  remove: removeBlock,
};

/** Phase WP: what the ruler asks of the pages. */
export const pagesRuler = {
  /** The page the caret is on, as `{ page, el, w, h, scale }` (points;
   * CSS pixels per point), or null with no caret on the pages. */
  caretPage() {
    const at = live.mode === 'pages' && live.focus && live.focus.at;
    const p = at && live.pages[at.page];
    // On a free-layout page the text's edges are its frame's.
    return p && !canvas.section(at.page) ? { page: at.page, el: p.el, w: p.w, h: p.h, scale: scale() } : null;
  },
};

/** Phase 14: what `canvasedit.js` asks of the pages. */
export const pagesCanvas = {
  /** The pages, `{ el, w, h }` (points), and the CSS pixels per point. */
  pages: () => live.pages,
  scale,
  /** The page (0-based) section `id` starts on, as last laid out, or -1. */
  start: (id) => (live.sections.find((s) => s.id === id)?.page ?? 0) - 1,
  /** The block with the caret, or null with no caret on the pages. */
  caretBlock: () => (live.focus ? live.focus.block : null),
  /** Where it is drawn, `{ page, x, top, bottom }` (points), or null. */
  caretBox: () => live.focus?.at || null,
  /** The section (`attrs`) with the caret, or null. */
  caretSection: () => (live.focus ? sectionOfBlock(live.focus.block) : null),
  /** Where `blocks` are on the pages: the box (points) of each one's
   * picture, chart or equation, else of its text; with an `area` (Rust's
   * `LiveArea`), of what is in it. */
  async boxes(blocks, area = null) {
    await settled();
    const r = await call('live_blocks', area ? { blocks, area } : { blocks });
    return r.kind === 'live_figures' ? r.figures : [];
  },
  /** Lets go of the caret and of a selected picture. */
  letGo() {
    clearCaret();
    live.caption = null;
    selectFigure(null);
  },
  change: changeReport,
  /** Runs `edit` on the report after the keys before it; the caret then goes
   * where it left the classic editor's cursor. */
  write(edit) {
    live.keys = live.keys.then(async () => {
      await caughtUp();
      if (edit() === false) return;
      live.caption = null;
      live.follow = true;
      live.goal = null;
      relayout();
      focusPages();
    });
  },
  /** Puts the caret in the text `within` (`canvas.beside`'s) nearest to
   * `point`. */
  async caret(point, within) {
    await caughtUp();
    const hit = await caretAt(point, within);
    if (!hit) return false;
    clearCaret();
    live.caption = null;
    live.anchor = hit;
    live.focus = hit;
    drawCaret(hit.at);
    revealCaret();
    return true;
  },
  /** Brings the screen box `box` into view. */
  show: (box) => bringIntoView(box, 24),
};

/** Puts `drawing` of each page's own `marks` in its layer `name`. */
function drawOver(name, marks, drawing) {
  live.pages.forEach((p, page) => {
    const layer = p.el.querySelector(name);
    const own = marks.filter((m) => m.page === page);
    if (own.length || layer.firstChild) fill(layer, own.length ? drawing(own, p.w, p.h) : null);
  });
}

/** Phase 11 part 6: what `hidden.js` asks of the pages. */
export const pagesHidden = {
  pages: pagesProof.pages,
  /** Shows `marks` (`live_hidden`'s) in place of those before;
   * `drawing(marks, w, h)` makes one page's picture, in points. */
  draw: (marks, drawing) => drawOver('.live-hidden', marks, drawing),
};

/** Phase TC: the same for `changes.js`. */
export const pagesChanges = {
  draw: (marks, drawing) => drawOver('.live-changes', marks, drawing),
};

/** Phase TC: what `review.js` asks of the pages. */
export const pagesReview = {
  /** Selects the words at `place` and brings them on screen; without one
   * (or in a note), brings the block `id`, or the note, there. */
  async go(place, id) {
    if (place && place.footnote === undefined) {
      selectFound(place);
      return;
    }
    await caughtUp();
    const r = place ? await call('live_marks', { places: [place] }) : await call('live_blocks', { blocks: [id] });
    const box = r.marks?.[0]?.at || r.figures?.[0];
    if (box) pagesComments.show(box);
  },
};

/** Phase TC: the pages with all tracked changes accepted. Places on them
 * are not those in the report, so nothing there can be selected or edited,
 * and what is drawn over the pages is hidden (`.final` in app.css). */
export const pagesFinal = {
  on: () => live.final,
  set(on_) {
    live.final = on_;
    $('page-editor').classList.toggle('final', on_);
    if (live.mode === 'pages') {
      window.clearTimeout(live.timer);
      relayout();
    }
    emit('final-text', on_);
  },
};

/** How far a key scrolls pages that are only read, in screens. */
const READ_KEYS = { ArrowDown: 0.1, ArrowUp: -0.1, PageDown: 0.9, PageUp: -0.9, ' ': 0.9, Home: -Infinity, End: Infinity };

/** Keeps what the user does on pages that are only read from the editor;
 * shortcuts still go through. */
function onlyRead(e) {
  if (!live.final) return;
  const editor = $('page-editor');
  if (e.type === 'keydown') {
    if (e.ctrlKey || e.metaKey || e.altKey || /^(F\d+|Tab)$/.test(e.key) || e.target.closest('#final-note')) return;
    const far = READ_KEYS[e.key];
    if (far) editor.scrollTop = Math.max(0, Math.min(editor.scrollHeight, editor.scrollTop + far * editor.clientHeight));
  } else if (e.type === 'mousedown' && !e.target.closest('.live-page')) return; // the scroll bar
  e.preventDefault();
  e.stopPropagation();
}

/** A right-click on the pages asks this first; true when it opened a menu
 * for the text there. */
let textMenu = () => false;

export function setTextMenu(open) {
  textMenu = open;
}

// ---------------------------------------------------------- thumbnails, two pages

/** Phase 11 part 4: what the thumbnails panel asks of the pages. */
export const pagesView = {
  /** Each page's size in points; an empty report shows one blank page. */
  sizes: () => (live.pages.length ? live.pages.map((p) => [p.w, p.h]) : [A4]),
  /** Page `i`'s picture as last drawn (an object URL), or null. */
  picture: (i) => live.pages[i]?.url || null,
  /** Fetches the pictures of `pages` that are missing or old; each batch
   * that comes in emits 'page-pictures'. */
  want(pages) {
    if (!live.busy) fetchPictures(pages);
  },
  /** The page on show in the editor, from where the pages are now: right
   * after a long scroll `live.visible` still has the pages from before. */
  shown() {
    return pageShown(
      live.pages.map((p, i) => [i, p.el.getBoundingClientRect()]),
      $('page-editor').getBoundingClientRect(),
    );
  },
  /** Scrolls to the top of page `i`; true when that moved the pages. */
  go(i) {
    const p = live.pages[i];
    if (!p) return false;
    const editor = $('page-editor');
    const from = [editor.scrollTop, editor.scrollLeft];
    const view = editor.getBoundingClientRect();
    const box = p.el.getBoundingClientRect();
    editor.scrollTop += box.top - view.top - PAGE_TOP;
    if (box.left < view.left || box.right > view.right) editor.scrollLeft += box.left - view.left - PAGE_TOP;
    return editor.scrollTop !== from[0] || editor.scrollLeft !== from[1];
  },
};

/** Phase 13: goes to page `i` for `goto.js`: the caret to its first text,
 * so typing goes on there, and its top on screen. */
export function goToPage(i) {
  focusPages();
  live.keys = live.keys.then(async () => {
    await caughtUp();
    const hit = live.final ? null : await caretAt({ page: i, x: 0, y: 0 });
    if (hit && hit.at && hit.at.page === i) {
      clearCaret();
      live.caption = null;
      selectFigure(null);
      live.anchor = hit;
      live.focus = hit;
      drawCaret(hit.at);
    }
    pagesView.go(i);
  });
}

/** Two pages side by side, at a zoom where both fit, or one below the
 * other again at the zoom before. The page on show stays on show. */
function showTwoPages(two) {
  if (live.mode !== 'pages') setEditorMode('pages');
  if (Boolean(live.two) === two) return;
  const page = pagesView.shown();
  const before = live.two;
  live.two = two ? { before: live.zoom, set: 0 } : null;
  $('live-pages').classList.toggle('two', two);
  $('btn-two-pages').classList.toggle('btn-active', two);
  $('btn-two-pages').setAttribute('aria-pressed', String(two));
  if (two) {
    setZoom(Math.min(live.zoom, pageWidthZoom()));
    live.two.set = live.zoom;
  } else if (live.zoom === before.set) setZoom(before.before);
  // The caret's text box and the caret are drawn again where they now are.
  if (live.focus && live.focus.at && !live.figure) drawCaret(live.focus.at);
  pagesView.go(page);
  focusPages();
}

// ---------------------------------------------------------- zoom

/** Sets the pages' zoom, keeping the point under (`clientX`, `clientY`)
 * (or the middle of the view) where it was. The page pictures are SVG, so
 * they stay sharp at any zoom. */
function setZoom(zoom, clientX = null, clientY = null) {
  const z = Math.min(ZOOMS[ZOOMS.length - 1], Math.max(ZOOMS[0], zoom));
  if (Math.abs(z - live.zoom) < 1e-6) return;
  const editor = $('page-editor');
  const box = editor.getBoundingClientRect();
  const ox = clientX === null ? editor.clientWidth / 2 : clientX - box.left;
  const oy = clientY === null ? editor.clientHeight / 2 : clientY - box.top;
  const fx = (editor.scrollLeft + ox) / Math.max(1, editor.scrollWidth);
  const fy = (editor.scrollTop + oy) / Math.max(1, editor.scrollHeight);
  closeRunningBox();
  if (live.cellBox) finishCell(null);
  live.zoom = z;
  for (const p of live.pages) sizeSheet(p.el, [p.w, p.h]);
  const paper = editor.querySelector('.live-paper');
  if (paper) sizeSheet(paper, A4);
  editor.scrollLeft = fx * editor.scrollWidth - ox;
  editor.scrollTop = fy * editor.scrollHeight - oy;
  if (live.focus && live.focus.at && !live.figure) drawCaret(live.focus.at);
  drawShade(live.shade);
  drawFound();
  drawMarks('.live-proofs', live.proof.marks, live.proof.look);
  drawMarks('.live-comments', live.comments.marks, live.comments.look);
  drawFigure();
  showZoom();
  emit('pages-zoomed');
}

/** The zoom that fits the widest page (or two, side by side) across the
 * editor. */
function pageWidthZoom() {
  return fitZoom(pagesView.sizes().map(([w]) => w), $('page-editor').clientWidth - 48, Boolean(live.two));
}

/** Ctrl+wheel zooms the pages (a trackpad's small steps add up). */
function onWheel(e) {
  if (!e.ctrlKey) return;
  e.preventDefault();
  live.wheel += e.deltaY;
  if (Math.abs(live.wheel) < 40) return;
  const dir = live.wheel < 0 ? 1 : -1;
  live.wheel = 0;
  setZoom(zoomStep(live.zoom, dir), e.clientX, e.clientY);
}

/** The zoom box: its levels, Page width, and the zoom now. */
function showZoom() {
  const select = $('page-zoom');
  if (!select) return;
  const now = String(Math.round(live.zoom * 100));
  if (![...select.options].some((o) => o.value === now)) {
    for (const o of [...select.options]) if (o.dataset.extra) o.remove();
    select.append(h('option', { value: now, 'data-extra': '1' }, `${now}%`));
  }
  select.value = now;
}

function initZoom() {
  const select = $('page-zoom');
  if (!select) return;
  fill(
    select,
    ZOOMS.map((z) => h('option', { value: String(Math.round(z * 100)) }, `${Math.round(z * 100)}%`)),
    h('option', { value: 'width' }, 'Page width'),
  );
  select.addEventListener('change', () => {
    setZoom(select.value === 'width' ? pageWidthZoom() : Number(select.value) / 100);
    showZoom();
    focusPages();
  });
  showZoom();
}

// ---------------------------------------------------------------- start

export function initPageEditor() {
  const editor = $('page-editor');
  live.observer = new IntersectionObserver(
    (entries) => {
      for (const en of entries) {
        const i = Number(en.target.dataset.page);
        if (en.isIntersecting) live.visible.add(i);
        else live.visible.delete(i);
      }
      fetchPictures();
      emit('pages-on-screen');
    },
    { root: editor, rootMargin: '800px 0px' },
  );
  for (const type of ['mousedown', 'dblclick', 'contextmenu', 'keydown', 'copy', 'cut', 'paste', 'beforeinput', 'compositionstart', 'compositionend']) editor.addEventListener(type, onlyRead, true);
  editor.addEventListener('mousedown', (e) => {
    live.press = onMouseDown(e);
  });
  editor.addEventListener('dblclick', onDoubleClick);
  editor.addEventListener('contextmenu', onContextMenu);
  editor.addEventListener('wheel', onWheel, { passive: false });
  initZoom();
  window.addEventListener('mousemove', onMouseMove);
  window.addEventListener('mouseup', onMouseUp);
  editor.addEventListener('keydown', onKeyDown);
  editor.addEventListener('paste', onPaste);
  // Part 4: the keyboard goes to the text box at the caret, also when the
  // pages themselves are focused (Tab, a click beside the pages).
  const box = h('textarea', {
    id: 'page-input',
    class: 'page-input',
    'aria-label': 'Type on the pages',
    autocomplete: 'off',
    autocapitalize: 'off',
    spellcheck: 'false',
    rows: 1,
    // Part 5: Arabic being composed reads right to left in the box.
    dir: 'auto',
  });
  editor.appendChild(box);
  editor.addEventListener('focus', focusPages);
  box.addEventListener('beforeinput', onBeforeInput);
  box.addEventListener('compositionstart', () => box.classList.add('composing'));
  box.addEventListener('compositionend', onCompositionEnd);
  setFormatRunner((command) => {
    if (live.mode !== 'pages') return command();
    live.keys = live.keys.then(() => formatOnPage(command));
    return undefined;
  });
  setInsertRunner(insertAtCaret, insertRect);
  setPasteRunner({ run: pasteRunner, focus: () => (live.mode === 'pages' ? focusPages() : reportPaste.focus()) });
  $('btn-view-pages').addEventListener('click', () => pickEditor('pages'));
  $('btn-view-classic').addEventListener('click', () => pickEditor('classic'));
  on('writing-settings', takePicked);
  $('btn-two-pages').addEventListener('click', () => showTwoPages(!live.two));
  $('btn-back-to-pages').addEventListener('click', () => setEditorMode('pages'));
  const later = () => {
    window.clearTimeout(live.timer);
    window.clearTimeout(live.recheckTimer);
    live.timer = window.setTimeout(relayout, 400);
  };
  on('document-changed', later);
  on('calc-changed', later);
  on('document-loaded', () => {
    startPicked();
    startCaret();
    // The list of recent reports is made again: it may have changed.
    $('live-pages').querySelector('.start-recent')?.remove();
    // At once: until then the pages are those of the document before.
    window.clearTimeout(live.timer);
    relayout();
  });
  on('theme-changed', () => {
    if (live.mode === 'pages') relayout();
  });
  setEditorMode('pages');
}
