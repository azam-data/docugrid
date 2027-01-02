import test from 'node:test';
import assert from 'node:assert/strict';
import { PX_PER_PT, toPoints, caretStyle, shadeStyle, boxesByPage, isTypingKey, pagesWanting, caretKey, keepsGoal, isCopyKey, isSelectAllKey, isCutKey, undoKey, scrollToShow, formatKey, editPlainText, isInputMethodKey, firstLetterLength, cellStep, cellOf, addsRow, pivotGroupItems, cellAfterEdit, cellMenuEdits, cellMenuMerges, cellChanges, editFrom, marginAt, runningToText, textToRunning, sameRunning, dateChoices, draggedWidth, resizedEdges, figureAfter, fitZoom, pageUnder, pageShown, thumbSize, thumbStep, PAGE_GAP, ZOOMS } from '../../src/pagemath.js';

test('a click is turned into points on the page, kept on the page', () => {
  const rect = { left: 100, top: 50, width: 595 * PX_PER_PT, height: 842 * PX_PER_PT };
  const size = [595, 842];
  const p = toPoints(rect, size, 100 + 72 * PX_PER_PT, 50 + 144 * PX_PER_PT);
  assert.ok(Math.abs(p.x - 72) < 1e-9 && Math.abs(p.y - 144) < 1e-9);
  assert.deepEqual(toPoints(rect, size, 0, 10_000), { x: 0, y: 842 });
});

test('caret and shading boxes are drawn at the page scale', () => {
  assert.deepEqual(caretStyle({ page: 0, x: 72, top: 36, bottom: 48 }), { left: '96px', top: '48px', height: '16px' });
  assert.equal(caretStyle({ page: 0, x: 0, top: 5, bottom: 5 }).height, '1.33px', 'never flat');
  assert.deepEqual(shadeStyle({ page: 1, left: 0, top: 0, right: 36, bottom: 9 }, 2), { left: '0px', top: '0px', width: '72px', height: '18px' });
  const byPage = boxesByPage([{ page: 0 }, { page: 2 }, { page: 0 }]);
  assert.deepEqual([...byPage.keys()], [0, 2]);
  assert.equal(byPage.get(0).length, 2);
});

test('only keys that type hand over to the classic editor', () => {
  const k = (key, extra = {}) => isTypingKey({ key, ctrlKey: false, metaKey: false, altKey: false, ...extra });
  assert.ok(k('a') && k('অ') && k(' ') && k('Enter') && k('Backspace') && k('Delete'));
  assert.ok(!k('Process') && !k('a', { isComposing: true }), 'an input method composing goes to the text box');
  assert.ok(!k('Unidentified') && !k('ক্ষ'), 'keys that type several letters arrive as text');
  assert.ok(!k('ArrowLeft') && !k('Home') && !k('F1') && !k('Shift') && !k('Escape'));
  assert.ok(!k('c', { ctrlKey: true }) && !k('a', { altKey: true }));
});

test('only missing or old page pictures are fetched, a few at a time', () => {
  const pages = [{ url: 'u' }, { url: null }, { url: 'u', stale: true }, { url: null, loading: true }, { url: null }];
  assert.deepEqual(pagesWanting(pages, [0, 1, 2, 3, 4]), [1, 2, 4]);
  assert.deepEqual(pagesWanting(pages, [4, 1], 1), [4]);
  assert.deepEqual(pagesWanting(pages, [9]), []);
});

test('arrow keys, Home and End move the caret; Shift grows the selection', () => {
  const k = (key, extra = {}) => caretKey({ key, ctrlKey: false, shiftKey: false, metaKey: false, altKey: false, ...extra });
  assert.deepEqual(k('ArrowLeft'), { step: 'left', extend: false });
  assert.deepEqual(k('ArrowDown', { shiftKey: true }), { step: 'down', extend: true });
  assert.deepEqual(k('Home'), { step: 'line_start', extend: false });
  assert.deepEqual(k('End', { ctrlKey: true, shiftKey: true }), { step: 'doc_end', extend: true });
  assert.deepEqual(k('ArrowLeft', { ctrlKey: true }), { step: 'word_left', extend: false });
  assert.deepEqual(k('ArrowRight', { ctrlKey: true, shiftKey: true }), { step: 'word_right', extend: true });
  assert.equal(k('ArrowUp', { ctrlKey: true }), null, 'no paragraph steps');
  assert.equal(k('ArrowUp', { altKey: true }), null);
  assert.equal(k('a'), null);
  assert.deepEqual(k('PageDown'), { step: 'page_down', extend: false });
  assert.deepEqual(k('PageUp', { shiftKey: true }), { step: 'page_up', extend: true });
  assert.equal(k('PageDown', { ctrlKey: true }), null);
  assert.ok(keepsGoal('down') && keepsGoal('page_up') && !keepsGoal('word_left') && !keepsGoal('line_end'));
});

test('Ctrl+C and Ctrl+Insert copy; Ctrl+A selects all', () => {
  const e = (key, extra = {}) => ({ key, ctrlKey: true, shiftKey: false, metaKey: false, altKey: false, ...extra });
  assert.ok(isCopyKey(e('c')) && isCopyKey(e('C')) && isCopyKey(e('Insert')));
  assert.ok(!isCopyKey(e('c', { ctrlKey: false })) && !isCopyKey(e('v')) && !isCopyKey(e('c', { shiftKey: true })));
  assert.ok(isSelectAllKey(e('a')) && !isSelectAllKey(e('a', { ctrlKey: false })));
});

test('cut, undo and redo keys are told apart (Phase 9 part 2)', () => {
  const k = (key, mods = {}) => ({ key, ctrlKey: true, shiftKey: false, altKey: false, metaKey: false, ...mods });
  assert.ok(isCutKey(k('x')) && isCutKey(k('X')) && isCutKey(k('Delete', { ctrlKey: false, shiftKey: true })));
  assert.ok(!isCutKey(k('x', { ctrlKey: false })) && !isCutKey(k('Delete', { ctrlKey: false })) && !isCutKey(k('c')));
  assert.equal(undoKey(k('z')), 'undo');
  assert.equal(undoKey(k('Z', { shiftKey: true })), 'redo');
  assert.equal(undoKey(k('y')), 'redo');
  assert.equal(undoKey(k('z', { ctrlKey: false })), null);
  assert.equal(undoKey(k('z', { altKey: true })), null);
  assert.equal(undoKey(k('v')), null);
});

test('a caret off screen is scrolled into view', () => {
  const view = { top: 100, bottom: 600 };
  assert.equal(scrollToShow({ top: 300, bottom: 316 }, view), 0);
  assert.equal(scrollToShow({ top: 700, bottom: 716 }, view), 140);
  assert.equal(scrollToShow({ top: 50, bottom: 66 }, view), -74);
});

test('Ctrl+B, Ctrl+I and Ctrl+U format on the pages', () => {
  const k = (key, more = {}) => ({ key, ctrlKey: true, altKey: false, metaKey: false, shiftKey: false, ...more });
  assert.equal(formatKey(k('b')), 'bold');
  assert.equal(formatKey(k('I')), 'italic');
  assert.equal(formatKey(k('u')), 'underline');
  assert.equal(formatKey(k('b', { shiftKey: true })), null);
  assert.equal(formatKey(k('b', { ctrlKey: false })), null);
  assert.equal(formatKey(k('=', { code: 'Equal' })), 'subscript');
  assert.equal(formatKey(k('+', { code: 'Equal', shiftKey: true })), 'superscript');
  assert.equal(formatKey(k('+', { code: 'NumpadAdd' })), null);
  assert.equal(formatKey(k('x')), null);
});

test('Word’s keys align on the pages', () => {
  const k = (key, more = {}) => formatKey({ key, ctrlKey: true, altKey: false, metaKey: false, shiftKey: false, ...more });
  assert.deepEqual(['l', 'E', 'r', 'j'].map((key) => k(key)), ['alignStart', 'alignCenter', 'alignEnd', 'alignJustify']);
  assert.equal(k('E', { shiftKey: true }), null, 'tracks changes');
});

test('typing in a caption edits its plain text', () => {
  assert.deepEqual(editPlainText('Deposits', 8, 8, 'text', '!'), { text: 'Deposits!', caret: 9 });
  assert.deepEqual(editPlainText('Deposits', 0, 3, 'text', 'X'), { text: 'Xosits', caret: 1 });
  assert.deepEqual(editPlainText('Deposits', 3, 0, 'back'), { text: 'osits', caret: 0 }, 'a selection goes');
  assert.deepEqual(editPlainText('ab', 1, 1, 'back'), { text: 'b', caret: 0 });
  assert.deepEqual(editPlainText('ab', 1, 1, 'delete'), { text: 'a', caret: 1 });
  assert.deepEqual(editPlainText('ab', 0, 0, 'back'), { text: 'ab', caret: 0 }, 'nothing before');
  assert.deepEqual(editPlainText('ab', 2, 2, 'delete'), { text: 'ab', caret: 2 }, 'nothing after');
  assert.deepEqual(editPlainText('a😀', 3, 3, 'back'), { text: 'a', caret: 1 }, 'two units go whole');
  assert.deepEqual(editPlainText('😀a', 0, 0, 'delete'), { text: 'a', caret: 0 });
  assert.equal(editPlainText('ab', 1, 1, 'enter'), null);
});

test('Delete takes a whole letter: a conjunct, a vowel sign, an emoji', () => {
  assert.equal(firstLetterLength(''), 0);
  assert.equal(firstLetterLength('ab'), 1);
  assert.equal(firstLetterLength('কি ও'), 2, 'a consonant with its vowel sign');
  assert.equal(firstLetterLength('e\u0301x'), 2, 'a letter with its accent');
  assert.equal(firstLetterLength('😀x'), 2, 'two UTF-16 units');
  assert.equal(firstLetterLength('سلام'), 1, 'Arabic letters one by one');
});

test('an input method composing is told apart', () => {
  assert.ok(isInputMethodKey({ key: 'Process' }));
  assert.ok(isInputMethodKey({ key: 'a', isComposing: true }));
  assert.ok(isInputMethodKey({ key: 'Unidentified', keyCode: 229 }));
  assert.ok(!isInputMethodKey({ key: 'a', keyCode: 65 }));
});

test('Tab and Enter step through a table cell by cell (Phase 10 part 1)', () => {
  const size = { rows: 2, columns: 3 };
  assert.deepEqual(cellStep({ row: 1, col: 0 }, 'Tab', false, size), { row: 1, col: 1 });
  assert.deepEqual(cellStep({ row: 1, col: 2 }, 'Tab', false, size), { row: 2, col: 0 }, 'on to the next row');
  assert.equal(cellStep({ row: 2, col: 2 }, 'Tab', false, size), null, 'the last cell');
  assert.deepEqual(cellStep({ row: 1, col: 0 }, 'Tab', true, size), { row: 0, col: 2 }, 'back to the row above');
  assert.equal(cellStep({ row: 0, col: 0 }, 'Tab', true, size), null, 'the first cell');
  assert.deepEqual(cellStep({ row: 0, col: 1 }, 'Enter', false, size), { row: 1, col: 1 });
  assert.deepEqual(cellStep({ row: 2, col: 1 }, 'Enter', true, size), { row: 1, col: 1 });
  assert.equal(cellStep({ row: 2, col: 1 }, 'Enter', false, size), null, 'below the last row');
  assert.equal(cellStep({ row: 1, col: 1 }, 'a', false, size), null);
});

test('a caret in a table cell names the cell', () => {
  assert.deepEqual(cellOf({ block: 'tb', slot: { cell: { row: 1, col: 2 } } }), { block: 'tb', row: 1, col: 2 });
  assert.equal(cellOf({ block: 'p1', slot: 'body' }), null);
  assert.equal(cellOf({ block: 'l1', slot: { item: [0] } }), null);
  assert.equal(cellOf(null), null);
});

test('Tab in the last cell adds a row (Phase 10 part 2)', () => {
  const size = { rows: 2, columns: 3 };
  assert.ok(addsRow({ row: 2, col: 2 }, 'Tab', false, size));
  assert.ok(!addsRow({ row: 2, col: 2 }, 'Tab', true, size), 'Shift+Tab goes back');
  assert.ok(!addsRow({ row: 2, col: 2 }, 'Enter', false, size), 'Enter stops in the last row');
  assert.ok(!addsRow({ row: 1, col: 2 }, 'Tab', false, size));
  assert.ok(addsRow({ row: 0, col: 1 }, 'Tab', false, { rows: 0, columns: 2 }), 'a table with no data rows');
});

test('a merged cell is one step, and edits count from its far side (Phase WP session 10)', () => {
  // A title over row 1, and column 0 of rows 2 and 3.
  const size = { rows: 3, columns: 3, merges: [{ row: 1, col: 0, rows: 1, cols: 3 }, { row: 2, col: 0, rows: 2, cols: 1 }] };
  assert.deepEqual(cellStep({ row: 1, col: 0 }, 'Tab', false, size), { row: 2, col: 0 });
  assert.deepEqual(cellStep({ row: 2, col: 2 }, 'Tab', false, size), { row: 3, col: 1 });
  assert.deepEqual(cellStep({ row: 3, col: 1 }, 'Tab', true, size), { row: 2, col: 2 });
  assert.deepEqual(cellStep({ row: 0, col: 2 }, 'Enter', false, size), { row: 1, col: 0 });
  assert.equal(cellStep({ row: 2, col: 0 }, 'Enter', false, size), null);
  const last = { rows: 1, columns: 2, merges: [{ row: 1, col: 0, rows: 1, cols: 2 }] };
  assert.ok(addsRow({ row: 1, col: 0 }, 'Tab', false, last));
  assert.deepEqual(editFrom({ row: 2, col: 0 }, 'row_below', size), { row: 3, col: 0 });
  assert.deepEqual(editFrom({ row: 1, col: 0 }, 'column_right', size), { row: 1, col: 2 });
  assert.deepEqual(editFrom({ row: 2, col: 0 }, 'row_above', size), { row: 2, col: 0 });
  assert.deepEqual(cellMenuMerges({ row: 2, col: 0 }, size), [
    ['merge', 'Merge with the cell on the right', { row: 2, col: 0, rows: 2, cols: 2 }],
    ['unmerge', 'Unmerge cells', { row: 2, col: 0, rows: 2, cols: 1 }],
  ]);
  assert.deepEqual(cellMenuMerges({ row: 0, col: 1 }, { rows: 3, columns: 2 }), [], 'names merge with names only');
});

test('the Table tab has on what the cell can take', () => {
  const size = { rows: 2, columns: 2 };
  assert.deepEqual(cellChanges({ row: 1, col: 0 }, size), ['row_above', 'row_below', 'delete_row', 'column_left', 'column_right', 'delete_column', 'merge_right', 'merge_below']);
  assert.deepEqual(cellChanges({ row: 0, col: 1 }, size), ['row_below', 'column_left', 'column_right', 'delete_column'], 'a column name');
  assert.ok(!cellChanges({ row: 1, col: 0 }, { rows: 2, columns: 1 }).includes('delete_column'), 'the only column stays');
  assert.ok(cellChanges({ row: 1, col: 0 }, { ...size, merges: [{ row: 1, col: 0, rows: 1, cols: 2 }] }).includes('unmerge'));
  assert.deepEqual(cellChanges({ row: 1, col: 0 }, { ...size, source: 'Loans' }), [], 'rows and columns of a pipeline are its own');
});

test('after a row or column edit the caret goes to the matching cell', () => {
  const size = { rows: 3, columns: 3 };
  const at = { row: 2, col: 1 };
  assert.deepEqual(cellAfterEdit(at, 'row_above', size), { row: 2, col: 1 }, 'the new row');
  assert.deepEqual(cellAfterEdit(at, 'row_below', size), { row: 3, col: 1 });
  assert.deepEqual(cellAfterEdit(at, 'column_left', size), { row: 2, col: 1 });
  assert.deepEqual(cellAfterEdit(at, 'column_right', size), { row: 2, col: 2 });
  assert.deepEqual(cellAfterEdit({ row: 3, col: 1 }, 'delete_row', size), { row: 2, col: 1 }, 'the row above');
  assert.deepEqual(cellAfterEdit({ row: 1, col: 1 }, 'delete_row', { rows: 1, columns: 3 }), { row: 0, col: 1 }, 'the column names');
  assert.deepEqual(cellAfterEdit({ row: 1, col: 2 }, 'delete_column', size), { row: 1, col: 1 }, 'the column left of it');
  assert.deepEqual(cellAfterEdit({ row: 1, col: 0 }, 'delete_column', size), { row: 1, col: 0 });
});

test('the column names take no row above them and are not deleted', () => {
  const edits = (cell) => cellMenuEdits(cell).filter(Boolean).map(([e]) => e);
  assert.deepEqual(edits({ row: 1, col: 0 }), ['row_above', 'row_below', 'delete_row', 'column_left', 'column_right', 'delete_column']);
  assert.deepEqual(edits({ row: 0, col: 0 }), ['row_below', 'column_left', 'column_right', 'delete_column']);
});

test('marginAt finds the header and footer margins (Phase 10 part 3)', () => {
  const margins = { top: 25, bottom: 22, left: 22, right: 22 };
  // A4: 841.89 points tall; 25 mm is 70.87 points, 22 mm 62.36.
  assert.equal(marginAt(10, 841.89, margins), 'header');
  assert.equal(marginAt(70, 841.89, margins), 'header');
  assert.equal(marginAt(72, 841.89, margins), null);
  assert.equal(marginAt(400, 841.89, margins), null);
  assert.equal(marginAt(780, 841.89, margins), 'footer');
  assert.equal(marginAt(10, 841.89, null), null);
});

test('a header slot reads and writes as text with fields', () => {
  const parts = [{ type: 'text', text: 'Page ' }, { type: 'page_number' }, { type: 'text', text: ' of ' }, { type: 'page_count' }];
  assert.equal(runningToText(parts), 'Page {page} of {pages}');
  assert.deepEqual(textToRunning('Page {page} of {pages}'), parts);
  assert.deepEqual(textToRunning('{title} — {section}'), [{ type: 'document_title' }, { type: 'text', text: ' — ' }, { type: 'section_title' }]);
  // Other braces stay text; an empty box is an empty slot.
  assert.deepEqual(textToRunning('{x} {page'), [{ type: 'text', text: '{x} {page' }]);
  assert.deepEqual(textToRunning(''), []);
  assert.equal(runningToText([]), '');
  assert.deepEqual(textToRunning('পৃষ্ঠা {page}'), [{ type: 'text', text: 'পৃষ্ঠা ' }, { type: 'page_number' }]);
  assert.ok(sameRunning({ start: parts, center: [], end: [] }, { start: textToRunning(runningToText(parts)), center: [], end: [] }));
});

test('a date and a picture go into a slot and come back', () => {
  const logo = { type: 'picture', asset: 'a.png', height_mm: 12 };
  const seal = { type: 'picture', asset: 'b.png', height_mm: 8 };
  const pictures = [];
  const start = [logo, { type: 'text', text: ' made ' }, { type: 'date', style: 'long' }];
  assert.equal(runningToText(start, pictures), '{picture 1} made {date}');
  assert.equal(runningToText([seal, { type: 'date', style: 'iso' }], pictures), '{picture 2}{date:iso}');
  assert.deepEqual(textToRunning('{picture 1} made {date}', pictures), start);
  assert.deepEqual(textToRunning('{picture 2}', pictures), [seal]);
  // A picture or style that isn't there is text.
  assert.deepEqual(textToRunning('{picture 3}{date:x}', pictures), [{ type: 'text', text: '{picture 3}{date:x}' }]);
  const day = new Date(2026, 11, 4);
  assert.deepEqual(dateChoices(day), [
    ['{date}', '4 December 2026'],
    ['{date:short}', '4 Dec 2026'],
    ['{date:numeric}', '04/12/2026'],
    ['{date:iso}', '2026-12-04'],
    ['{date:month}', 'December 2026'],
    ['{date:bangla}', '৪ ডিসেম্বর ২০২৬'],
  ]);
});

test('a picture at the left or right is resized from the edge it stands at', () => {
  const box = { left: 100, right: 200 };
  assert.equal(draggedWidth(100, 'e', 10), 120);
  assert.equal(draggedWidth(100, 'e', 10, 'left'), 110);
  assert.equal(draggedWidth(100, 'w', -10, 'right'), 110);
  assert.deepEqual(resizedEdges(box, 'left', 110), { left: 100, right: 210 });
  assert.deepEqual(resizedEdges(box, 'right', 110), { left: 90, right: 200 });
  assert.deepEqual(resizedEdges(box, 'center', 110), { left: 95, right: 205 });
});

test('text wraps at the left or right only, and not round a figure as wide as the column', () => {
  const picture = { width: null, place: 'center', wrap: false };
  assert.deepEqual(figureAfter('image', picture, { wrap: true }), { width: 50, place: 'right', wrap: true });
  // One that leaves room keeps its own width and its side.
  assert.deepEqual(figureAfter('image', { ...picture, place: 'left' }, { wrap: true }, 20), { width: null, place: 'left', wrap: true });
  const wrapped = { width: 40, place: 'left', wrap: true };
  assert.deepEqual(figureAfter('image', wrapped, { width: 30 }), { width: 30, place: 'left', wrap: true });
  assert.equal(figureAfter('image', wrapped, { place: 'center' }).wrap, false);
  const chart = figureAfter('chart', { width: 'full_margin', place: 'center', wrap: false }, { wrap: true });
  assert.deepEqual(chart, { width: 'half', place: 'right', wrap: true });
  assert.equal(figureAfter('chart', chart, { width: 'full_margin' }).wrap, false);
});

test('two pages side by side fit the room, one by its widest', () => {
  const portrait = 595.28;
  const room = 1000;
  const px = portrait * PX_PER_PT;
  assert.ok(Math.abs(fitZoom([portrait, portrait, portrait], room, false) - room / px) < 1e-9);
  assert.ok(Math.abs(fitZoom([portrait, portrait, portrait], room, true) - (room - PAGE_GAP) / (2 * px)) < 1e-9);
  // One page needs no room for a second.
  assert.equal(fitZoom([portrait], room, true), fitZoom([portrait], room, false));
  assert.equal(fitZoom([portrait, portrait], 10, true), ZOOMS[0]);
  assert.equal(fitZoom([], room, false), ZOOMS[ZOOMS.length - 1]);
});

test('a click goes to the page at its height, the nearest across', () => {
  const box = (left, top) => ({ left, top, right: left + 100, bottom: top + 140 });
  const two = [box(0, 0), box(118, 0), box(0, 158), box(118, 158)];
  assert.equal(pageUnder(two, 50, 50), 0);
  assert.equal(pageUnder(two, 130, 50), 1);
  assert.equal(pageUnder(two, 400, 200), 3);
  assert.equal(pageUnder(two, 105, 200), 2);
  assert.equal(pageUnder(two, 50, 149), -1);
});

test('the page on show is the one in the top third of the view', () => {
  const view = { top: 0, bottom: 300 };
  const box = (top) => ({ top, bottom: top + 400 });
  assert.equal(pageShown([[3, box(-350)], [4, box(68)]], view), 4);
  assert.equal(pageShown([[3, box(-200)], [4, box(218)]], view), 3);
  assert.equal(pageShown([[7, box(-900)]], view), 7);
  assert.equal(pageShown([], view), 0);
});

test('thumbnails keep the page shape and step by key', () => {
  assert.deepEqual(thumbSize([595.28, 841.89]), { width: 113, height: 160 });
  assert.deepEqual(thumbSize([841.89, 595.28]), { width: 132, height: 93 });
  assert.equal(thumbStep('ArrowDown', 0, 3), 1);
  assert.equal(thumbStep('ArrowDown', 2, 3), 2);
  assert.equal(thumbStep('PageUp', 3, 9), 0);
  assert.equal(thumbStep('End', 0, 9), 8);
  assert.equal(thumbStep('a', 0, 9), null);
  assert.equal(thumbStep('Home', 0, 0), null);
});

test('the cell menu closes and opens the groups of a pivot table', () => {
  const pivot = { view: 'view_2', groups: ['East', 'East > Gulshan'], outer: ['East', 'West'], closed: ['West'] };
  assert.deepEqual(pivotGroupItems(pivot), [
    ['Close group East > Gulshan', ['West', 'East > Gulshan']],
    ['Close group East', ['West', 'East']],
    ['Close all groups', ['West', 'East']],
    ['Open all groups', []],
  ]);
  assert.deepEqual(pivotGroupItems({ ...pivot, groups: ['West'], closed: ['West', 'East'] }), [
    ['Open group West', ['East']],
    ['Open all groups', []],
  ]);
  assert.deepEqual(pivotGroupItems(undefined), []);
});
