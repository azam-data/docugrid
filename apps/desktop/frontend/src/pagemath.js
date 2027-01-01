// The page editor's arithmetic (Phase 7 parts 3 and 4): points on the
// laid-out pages to pixels on screen and back, which keys mean typing and
// which move the caret. Pure functions, so they can be tested without a
// page.

import { formatDate } from './pagelook.js';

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

/** Whether a key press types one letter, deletes or breaks a line, so the
 * page editor takes it from the keyboard. Shortcuts with Ctrl, Alt or the
 * Windows key, moving keys and function keys are not typing. Nor are an
 * input method's keys (Phase 9 part 4): they reach the page editor's text
 * box, whose text arrives when the input method gives it (see
 * `isInputMethodKey`), as do keys that type more than one letter. */
export function isTypingKey(e) {
  if (e.ctrlKey || e.metaKey || e.altKey) return false;
  if (isInputMethodKey(e)) return false;
  if (e.key === 'Enter' || e.key === 'Backspace' || e.key === 'Delete') return true;
  return typeof e.key === 'string' && [...e.key].length === 1;
}

/** The next pages to fetch: those in `wanted` (in order) that have no
 * picture or an old one, at most `max`. `pages` is the list of page states
 * (`{ url, stale }`). */
export function pagesWanting(pages, wanted, max = MAX_SVGS) {
  const out = [];
  for (const i of wanted) {
    const p = pages[i];
    if (p && (!p.url || p.stale) && !p.loading) out.push(i);
    if (out.length >= max) break;
  }
  return out;
}

/** Where a key moves the caret on the pages: `{ step, extend }`, with the
 * step as the app core names it and `extend` when Shift is held (to grow
 * the selection), or null for any other key. Ctrl with Home or End goes to
 * the document's start or end, Ctrl with Left or Right a word. */
export function caretKey(e) {
  if (e.altKey || e.metaKey) return null;
  const plain = {
    ArrowLeft: 'left',
    ArrowRight: 'right',
    ArrowUp: 'up',
    ArrowDown: 'down',
    Home: 'line_start',
    End: 'line_end',
    PageUp: 'page_up',
    PageDown: 'page_down',
  };
  const ctrl = {
    ArrowLeft: 'word_left',
    ArrowRight: 'word_right',
    Home: 'doc_start',
    End: 'doc_end',
  };
  const step = (e.ctrlKey ? ctrl : plain)[e.key];
  return step ? { step, extend: e.shiftKey } : null;
}

/** Whether a step keeps the distance across the page that Up and Down aim
 * for (the keys that go up or down: arrows and Page Up / Page Down). */
export function keepsGoal(step) {
  return step === 'up' || step === 'down' || step === 'page_up' || step === 'page_down';
}

/** Whether a key copies the selection: Ctrl+C or Ctrl+Insert. */
export function isCopyKey(e) {
  if (!e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return false;
  return e.key === 'c' || e.key === 'C' || e.key === 'Insert';
}

/** Whether a key cuts the selection: Ctrl+X or Shift+Delete. */
export function isCutKey(e) {
  if (e.altKey || e.metaKey) return false;
  if (e.ctrlKey && !e.shiftKey) return e.key === 'x' || e.key === 'X';
  return e.shiftKey && !e.ctrlKey && e.key === 'Delete';
}

/** 'undo' for Ctrl+Z, 'redo' for Ctrl+Y and Ctrl+Shift+Z, else null. */
export function undoKey(e) {
  if (!e.ctrlKey || e.altKey || e.metaKey) return null;
  const k = e.key.toLowerCase();
  if (k === 'z') return e.shiftKey ? 'redo' : 'undo';
  if (k === 'y' && !e.shiftKey) return 'redo';
  return null;
}

/** The = key of the letters' part of the keyboard, + with Shift on most. */
const isEqualsKey = (e) => e.code === 'Equal' || e.key === '=';

/** The formatting a key applies on the pages (Phase 9 part 3): 'bold'
 * for Ctrl+B, 'italic' for Ctrl+I, 'underline' for Ctrl+U, 'subscript' for
 * Ctrl+= and 'superscript' for Ctrl+Shift+= (Phase WP), and Word's keys to
 * align (Phase 12), else null. */
export function formatKey(e) {
  if (!e.ctrlKey || e.altKey || e.metaKey) return null;
  if (isEqualsKey(e)) return e.shiftKey ? 'superscript' : 'subscript';
  if (e.shiftKey) return null;
  const keys = { b: 'bold', i: 'italic', u: 'underline', l: 'alignStart', e: 'alignCenter', r: 'alignEnd', j: 'alignJustify' };
  return keys[e.key.toLowerCase()] || null;
}

/** A typing key applied to plain text such as a caption (Phase 9 part 3):
 * `kind` 'text' types `key` over the selection `anchor`..`head` (UTF-16
 * offsets), 'back' and 'delete' remove it or the letter before or after
 * (a letter written with two units goes whole). The new text and caret,
 * or null for a key plain text does not take (Enter). */
export function editPlainText(text, anchor, head, kind, key = '') {
  const from = Math.max(0, Math.min(anchor, head, text.length));
  const to = Math.min(Math.max(anchor, head), text.length);
  const cut = (a, b) => ({ text: text.slice(0, a) + text.slice(b), caret: a });
  if (kind === 'text') return { text: text.slice(0, from) + key + text.slice(to), caret: from + key.length };
  if (kind !== 'back' && kind !== 'delete') return null;
  if (from < to) return cut(from, to);
  const pair = (i) => /[\ud800-\udbff]/.test(text[i] || '') && /[\udc00-\udfff]/.test(text[i + 1] || '');
  if (kind === 'back') return from === 0 ? { text, caret: 0 } : cut(from - (pair(from - 2) ? 2 : 1), from);
  return from === text.length ? { text, caret: from } : cut(from, from + (pair(from) ? 2 : 1));
}

/** Whether a key selects the whole document: Ctrl+A. */
export function isSelectAllKey(e) {
  return e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && (e.key === 'a' || e.key === 'A');
}

/** How far to scroll (pixels, + is down) so that `box` (a caret's
 * `{top, bottom}` on screen) shows inside `view` (the scrolling area's
 * `{top, bottom}`), with `margin` pixels to spare; 0 when it shows. */
export function scrollToShow(box, view, margin = 24) {
  if (box.top < view.top + margin) return box.top - view.top - margin;
  if (box.bottom > view.bottom - margin) return box.bottom - view.bottom + margin;
  return 0;
}

/** Whether a key press belongs to an input method that is composing
 * (Phase 9 part 4): the page editor leaves it alone. */
export function isInputMethodKey(e) {
  return Boolean(e.isComposing) || e.key === 'Process' || e.keyCode === 229;
}

/** The length (UTF-16 units) of the first letter of `text` as a reader
 * sees it: a Bangla conjunct with its vowel signs, a letter with its
 * marks, an emoji. Delete takes this much (Phase 9 part 4); Backspace
 * takes one character, so a conjunct can be undone a key at a time as it
 * was typed. 0 for empty text. */
export function firstLetterLength(text) {
  if (!text) return 0;
  if (typeof Intl !== 'undefined' && Intl.Segmenter) {
    const first = new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(text)[Symbol.iterator]().next();
    if (!first.done) return first.value.segment.length;
  }
  return text.codePointAt(0) > 0xffff ? 2 : 1;
}

/** The merged cell of `merges` (`{row, col, rows, cols}` each) that a table
 * cell is part of, or the cell alone. */
export function spanOf({ row, col }, merges = []) {
  const over = (m) => row >= m.row && row < m.row + m.rows && col >= m.col && col < m.col + m.cols;
  return merges.find(over) || { row, col, rows: 1, cols: 1 };
}

/** Where a key takes the caret from table cell `cell` (`{row, col}`, row 0
 * the header row) on the pages (Phase 10 part 1), in a table of `rows`
 * data rows and `columns` columns: Enter down, Shift+Enter up, Tab right
 * and on to the next row's first cell, Shift+Tab left and back to the row
 * above's last cell. A merged cell is one step. Null when the key has
 * nowhere to go in the table. */
export function cellStep(cell, key, shift, { rows, columns, merges }) {
  const at = (row, col) => (row >= 0 && row <= rows && col >= 0 && col < columns ? { row, col } : null);
  const start = (c) => at(spanOf(c, merges).row, spanOf(c, merges).col);
  if (key === 'Enter') {
    const from = spanOf(cell, merges);
    const next = at(shift ? from.row - 1 : from.row + from.rows, cell.col);
    return next && start(next);
  }
  if (key !== 'Tab') return null;
  const step = (c) => {
    if (shift) return c.col > 0 ? at(c.row, c.col - 1) : at(c.row - 1, columns - 1);
    return c.col < columns - 1 ? at(c.row, c.col + 1) : at(c.row + 1, 0);
  };
  let next = step(cell);
  // Past the cells under a merged one.
  while (next && (start(next).row !== next.row || start(next).col !== next.col)) next = step(next);
  return next;
}

/** The table cell (`{block, row, col}`) a caret on the pages is in, or
 * null when it is in text (Phase 10 part 1). */
export function cellOf(caret) {
  const cell = caret && caret.slot && caret.slot.cell;
  return cell ? { block: caret.block, row: cell.row, col: cell.col } : null;
}

/** What the cell menu offers for the groups of a pivot table (`pivot` of a
 * live_cell answer): a label, and the groups that are closed after it. */
export function pivotGroupItems(pivot) {
  if (!pivot) return [];
  const { groups, outer, closed } = pivot;
  const items = groups.map((g) => (closed.includes(g) ? [`Open group ${g}`, closed.filter((c) => c !== g)] : [`Close group ${g}`, [...closed, g]]));
  // The innermost first: it is the one round the cell.
  items.reverse();
  if (outer.some((g) => !closed.includes(g))) items.push(['Close all groups', [...new Set([...closed, ...outer])]]);
  if (closed.length) items.push(['Open all groups', []]);
  return items;
}

/** Whether Tab in `cell` adds a row: it is the table's last cell (Phase 10
 * part 2). */
export function addsRow(cell, key, shift, size) {
  return key === 'Tab' && !shift && !cellStep(cell, key, shift, size);
}

/** The cell a row or column edit counts from: the far side of a merged cell
 * for a row below or a column to the right. */
export function editFrom(cell, edit, { merges }) {
  const span = spanOf(cell, merges);
  return {
    ...cell,
    row: edit === 'row_below' ? span.row + span.rows - 1 : cell.row,
    col: edit === 'column_right' ? span.col + span.cols - 1 : cell.col,
  };
}

/** The merges `cell` can take now, by name (`merge_right`, `merge_below`,
 * `unmerge`): `[change, label, cells]`, `cells` as `{row, col, rows, cols}`
 * counted from `cell`'s merged cell. The column names merge with each other
 * only. */
export function cellMerges(cell, { rows, columns, merges }) {
  const span = spanOf(cell, merges);
  const can = {};
  if (span.col + span.cols < columns) can.merge_right = ['merge', 'Merge with the cell on the right', { ...span, cols: span.cols + 1 }];
  if (cell.row > 0 && span.row + span.rows <= rows) can.merge_below = ['merge', 'Merge with the cell below', { ...span, rows: span.rows + 1 }];
  if (span.rows > 1 || span.cols > 1) can.unmerge = ['unmerge', 'Unmerge cells', span];
  return can;
}

/** The cell menu's merge items. */
export const cellMenuMerges = (cell, info) => Object.values(cellMerges(cell, info));

/** The cell (`{row, col}`) the caret goes to after `edit` made from
 * `cell` in a table of `rows` data rows and `columns` columns (counted
 * before the edit). */
export function cellAfterEdit(cell, edit, { rows, columns }) {
  const { row, col } = cell;
  switch (edit) {
    case 'row_above':
      return { row: Math.max(1, row), col };
    case 'row_below':
      return { row: row + 1, col };
    case 'delete_row':
      return { row: Math.max(0, Math.min(row, rows - 1)), col };
    case 'column_right':
      return { row, col: col + 1 };
    case 'delete_column':
      return { row, col: Math.max(0, Math.min(col, columns - 2)) };
    default:
      return { row, col };
  }
}

/** The cell menu's row and column items for a cell (Phase 10 part 2):
 * `[edit, label]` pairs, null between groups. The column names' row takes
 * no row above it and can't be deleted. */
export function cellMenuEdits(cell) {
  const rows = cell.row > 0 ? [['row_above', 'Insert row above'], ['row_below', 'Insert row below'], ['delete_row', 'Delete row']] : [['row_below', 'Insert row below']];
  return [...rows, null, ['column_left', 'Insert column left'], ['column_right', 'Insert column right'], ['delete_column', 'Delete column…']];
}

/** The row, column and merge changes that can be made at `cell` now, by
 * name: what the Table tab's buttons can do (Phase 13). None in a table
 * that a pipeline fills. */
export function cellChanges(cell, info) {
  if (info.source) return [];
  const edits = cellMenuEdits(cell).flatMap((item) => (item && !(item[0] === 'delete_column' && info.columns < 2) ? [item[0]] : []));
  return [...edits, ...Object.keys(cellMerges(cell, info))];
}

// ---------------------------------------------------------- headers and footers (Phase 10 part 3)

/** Points in a millimetre. */
const PT_PER_MM = 72 / 25.4;

/** Whether `y` (points from a page's top, on a page `height` points tall
 * with Master Page `margins` in mm) is in the header's margin ('header'),
 * the footer's ('footer'), or neither (null). */
export function marginAt(y, height, margins) {
  if (!margins) return null;
  if (y < margins.top * PT_PER_MM) return 'header';
  if (y > height - margins.bottom * PT_PER_MM) return 'footer';
  return null;
}

/** The fields a header or footer slot can hold, as written in its box. */
export const RUNNING_FIELDS = [
  ['page_number', '{page}', 'Page number'],
  ['page_count', '{pages}', 'Number of pages'],
  ['document_title', '{title}', 'Report title'],
  ['section_title', '{section}', 'Section title'],
];

/** The ways a date can be written (`DateStyle` in theme.rs); the first is
 * plain `{date}`. */
const DATE_STYLES = ['long', 'short', 'numeric', 'iso', 'month', 'bangla'];

const dateToken = (style) => (style === DATE_STYLES[0] ? '{date}' : `{date:${style}}`);

/** Each way of writing `day`: `[token, how it looks]`. */
export function dateChoices(day) {
  return DATE_STYLES.map((style) => [dateToken(style), formatDate(day, style)]);
}

/** A slot's parts as the text in its box: fields as `{page}` and the like.
 * Pictures are `{picture 1}`, by their place in `pictures`, which gets
 * those it doesn't have. */
export function runningToText(parts, pictures = []) {
  return (parts || [])
    .map((p) => {
      if (p.type === 'text') return p.text || '';
      if (p.type === 'date') return dateToken(p.style);
      if (p.type === 'picture') return `{picture ${pictures.push({ asset: p.asset, height_mm: p.height_mm })}}`;
      const f = RUNNING_FIELDS.find(([type]) => type === p.type);
      return f ? f[1] : '';
    })
    .join('');
}

/** The part that a field of the box stands for; null when it is not one. */
function fieldPart(token, pictures) {
  const field = RUNNING_FIELDS.find(([, t]) => t === token);
  if (field) return { type: field[0] };
  const style = DATE_STYLES.find((d) => dateToken(d) === token);
  if (style) return { type: 'date', style };
  const n = /^\{picture (\d+)\}$/.exec(token);
  const picture = n && pictures[n[1] - 1];
  return picture ? { type: 'picture', ...picture } : null;
}

/** The parts of a slot from the text in its box (`runningToText` read
 * back). Text other than the fields stays text, braces included. */
export function textToRunning(text, pictures = []) {
  const out = [];
  let words = '';
  const flush = () => {
    if (words) out.push({ type: 'text', text: words });
    words = '';
  };
  for (const piece of String(text || '').split(/(\{[^{}]*\})/)) {
    const part = fieldPart(piece, pictures);
    if (part) {
      flush();
      out.push(part);
    } else {
      words += piece;
    }
  }
  flush();
  return out;
}

/** The heights a picture in a header or footer can have, in millimetres. */
export const PICTURE_MM = { min: 3, max: 60, usual: 10 };

/** True when two headers or footers hold the same parts. */
export function sameRunning(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
}

// ---------------------------------------------------------- pictures and zoom (Phase 10 part 4)

/** The ways a picture or chart can stand across its column. */
export const PLACES = [
  ['left', 'Left'],
  ['center', 'Centre'],
  ['right', 'Right'],
];

/** The widest picture that keeps its width when its text is made to wrap, and
 * the width a wider one gets, in percent of the column. */
const WRAP_WIDEST = 60;
const WRAP_WIDTH = 50;

/** A picture's or chart's settings (`{ width, place, wrap }`) after `change`.
 * Text goes around it at the left or right only, and not when it is as wide
 * as the column: wrapping moves it there, and moving it back ends it. `shown`
 * is how wide a picture of its own width is now, in percent. */
export function figureAfter(kind, now, change, shown = 100) {
  const next = { ...now, ...change };
  if (change.wrap) {
    if (next.place === 'center') next.place = 'right';
    if (kind === 'chart') next.width = 'half';
    else if ((next.width ?? shown) > WRAP_WIDEST) next.width = WRAP_WIDTH;
  }
  if (next.place === 'center' || (kind === 'chart' && next.width !== 'half')) next.wrap = false;
  return next;
}

/** The left and right edges of a figure `width` wide while it is resized:
 * the edge it stands at, or its middle, stays (`from`: its box before). */
export function resizedEdges(from, place, width) {
  if (place === 'left') return { left: from.left, right: from.left + width };
  if (place === 'right') return { left: from.right - width, right: from.right };
  const middle = (from.left + from.right) / 2;
  return { left: middle - width / 2, right: middle + width / 2 };
}

/** The figure (`{ block, page, left, top, right, bottom }`, points) under
 * point `{ x, y }` on its page, if any; `slack` points around each counts,
 * so a handle just outside the drawing still picks it. */
export function figureAt(figures, point, slack = 0) {
  return (
    (figures || []).find(
      (f) => point.x >= f.left - slack && point.x <= f.right + slack && point.y >= f.top - slack && point.y <= f.bottom + slack,
    ) || null
  );
}

/** The pictures and charts among a page's figures: display equations
 * (`equation`, Phase 10 part 5) are not selected or resized. */
export function picturesOf(figures) {
  return (figures || []).filter((f) => !f.equation);
}

/** The display equation under point `{ x, y }`, if any. An equation's box
 * comes with its left edge only (`right` = `left`): it runs across its
 * column, `columnOf(block)` points wide. */
export function equationAt(figures, point, columnOf) {
  const boxes = (figures || []).filter((f) => f.equation).map((f) => ({ ...f, right: f.left + (columnOf(f.block) || 1e6) }));
  return figureAt(boxes, point);
}

/** The width (points) of the column a picture's width is a part of: the
 * Master Page's text width over its columns, as the PDF reckons it. */
export function columnWidthPt(look) {
  if (!look || !look.margins) return 0;
  const text = Math.max(10, look.width_mm - look.margins.left - look.margins.right);
  return (text / Math.max(1, look.columns || 1)) * PT_PER_MM;
}

/** A dragged handle's new width (points) for a figure `width` wide: a
 * centred figure grows on both sides by what the handle moved (`dx`,
 * points, right is +) away from the middle, one at the left or right
 * (`place`) on one side. `handle` is the corner or side: its name holds 'w'
 * for a left one, 'e' for a right. */
export function draggedWidth(width, handle, dx, place = 'center') {
  const sign = handle.includes('w') ? -1 : 1;
  const sides = place === 'center' ? 2 : 1;
  return Math.max(1, width + sides * sign * dx);
}

/** A width in points as a picture's width setting: percent of the column,
 * 10 to 100 (the report's own limits). */
export function widthPercent(widthPt, columnPt) {
  if (!(columnPt > 0)) return 100;
  return Math.min(100, Math.max(10, Math.round((widthPt / columnPt) * 100)));
}

/** A chart's width preset after a drag to `percent` of the column: under
 * three quarters is half width; wider keeps a landscape chart landscape. */
export function chartWidthFor(percent, was) {
  if (percent < 75) return 'half';
  return was === 'auto_landscape' ? 'auto_landscape' : 'full_margin';
}

/** The zoom levels of the pages, in the zoom box's order. */
export const ZOOMS = [0.5, 0.67, 0.75, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3];

/** The next zoom level up (`dir` 1) or down (-1) from `zoom`. */
export function zoomStep(zoom, dir) {
  if (dir > 0) return ZOOMS.find((z) => z > zoom + 1e-6) ?? ZOOMS[ZOOMS.length - 1];
  return [...ZOOMS].reverse().find((z) => z < zoom - 1e-6) ?? ZOOMS[0];
}

/** What a key means for the zoom: Ctrl with a + key of its own (as on the
 * number pad), - or 0 (100%). The = key is for superscript and subscript. */
export function zoomKey(e) {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return null;
  if (e.code === 'NumpadAdd' || (e.key === '+' && !isEqualsKey(e))) return 'in';
  if (e.key === '-' || e.key === '_' || e.code === 'NumpadSubtract') return 'out';
  if (e.key === '0' || e.code === 'Numpad0') return 'reset';
  return null;
}

// ---------------------------------------------------------- pages on screen

/** The space between pages (CSS pixels), as `.live-pages` in app.css. */
export const PAGE_GAP = 18;

/** The zoom at which the pages fit `room` pixels across: the widest one,
 * or with `two` the widest pair of columns. `widths` in points. */
export function fitZoom(widths, room, two) {
  const widest = (from, step) => widths.reduce((most, w, i) => (i % step === from ? Math.max(most, w) : most), 0);
  const across = two ? widest(0, 2) + widest(1, 2) : widest(0, 1);
  const gap = two && widths.length > 1 ? PAGE_GAP : 0;
  const zoom = (room - gap) / (across * PX_PER_PT || 1);
  return clamp(zoom, ZOOMS[0], ZOOMS[ZOOMS.length - 1]);
}

/** The page under a mouse position: of the pages (`rects`, their boxes on
 * screen) at that height, the nearest across. -1 between pages. */
export function pageUnder(rects, x, y) {
  let best = -1;
  let least = Infinity;
  rects.forEach((r, i) => {
    if (y < r.top || y > r.bottom) return;
    const off = Math.max(r.left - x, x - r.right, 0);
    if (off < least) [best, least] = [i, off];
  });
  return best;
}

/** The page on show: the first of `boxes` (`[page, box on screen]`, in
 * page order) that reaches below the top third of `view`. */
export function pageShown(boxes, view) {
  const line = view.top + (view.bottom - view.top) / 3;
  const found = boxes.find(([, box]) => box.bottom > line) || boxes[boxes.length - 1];
  return found ? found[0] : 0;
}

/** A thumbnail's size (pixels): the page's shape, as large as fits `most`. */
export function thumbSize([w, h], most = { width: 132, height: 160 }) {
  const k = Math.min(most.width / w, most.height / h);
  return { width: Math.round(w * k), height: Math.round(h * k) };
}

/** The page a key goes to from page `at` of `count` in the thumbnails, or
 * null for any other key. */
export function thumbStep(key, at, count) {
  const to = { ArrowUp: at - 1, ArrowDown: at + 1, ArrowLeft: at - 1, ArrowRight: at + 1, PageUp: at - 5, PageDown: at + 5, Home: 0, End: count - 1, Enter: at, ' ': at }[key];
  return to === undefined || !count ? null : clamp(to, 0, count - 1);
}
