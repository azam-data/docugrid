// Lengths in the units the user picks, and margins dragged on the rulers.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fromMm, lengthText, limitsText, rulerMarks, snapped, toMm, typedMm } from '../../src/unitsmodel.js';
import { draggedMargin, marginKey, setupFromForm, formFromSetup } from '../../src/pagesetupmodel.js';
import { formatFromForm, formFromFormat, rulerPlace } from '../../src/paragraphmodel.js';

test('a length shown in another unit and not touched stays exactly as it was', () => {
  for (const unit of ['mm', 'cm', 'inch']) {
    for (const mm of [22, 12.7, 215.9, 7.33, 1.23456]) assert.equal(typedMm(String(fromMm(mm, unit)), mm, unit), mm);
  }
  assert.equal(typedMm('1', 22, 'inch'), 25.4);
  assert.equal(typedMm('2.5', 22, 'cm'), 25);
  assert.ok(Number.isNaN(typedMm(' ', 22, 'cm')));
  assert.equal(toMm(0.5, 'inch'), 12.7);
});

test('lengths and limits in words', () => {
  assert.equal(lengthText(12.7, 'mm'), '12.7 mm');
  assert.equal(lengthText(12.7, 'cm'), '1.27 cm');
  assert.equal(lengthText(12.7, 'inch'), '0.5 in');
  assert.equal(limitsText(5, 80, 'mm'), '5 to 80 mm');
  assert.equal(limitsText(5, 80, 'inch'), '0.2 to 3.15 in');
  assert.match(setupFromForm({ ...formFromSetup(body), top: 2 }, 'cm').error, /0\.5 to 8 cm/);
  assert.match(formatFromForm({ ...formFromFormat(null), start: 200, end: 0, line: 1, before: NaN, after: NaN }, 'inch').error, /0 to 3\.94 in/);
});

test('a ruler numbers its whole centimetres, tens of mm or inches', () => {
  const labels = (length, unit) => rulerMarks(length, unit).filter((m) => m.label).map((m) => [m.mm, m.label]);
  assert.deepEqual(labels(31, 'cm'), [[10, '1'], [20, '2'], [30, '3']]);
  assert.deepEqual(labels(20, 'mm'), [[10, '10'], [20, '20']]);
  assert.deepEqual(labels(60, 'inch'), [[25.4, '1'], [50.8, '2']]);
  assert.equal(rulerMarks(25.4, 'inch').length, 9);
  assert.equal(rulerPlace(12.6), 125);
  assert.equal(rulerPlace(12.6, 'inch'), 127);
  assert.equal(snapped(12.6, 'cm'), 12.5);
});

const body = {
  label: 'Report Body',
  paper: 'a4',
  orientation: 'portrait',
  margins: { top: 25, bottom: 22, left: 20, right: 22 },
  binding: { width_mm: 0, side: 'left' },
  numbering: 'arabic',
  restart_numbering: false,
  mirror_margins: false,
  different_first: false,
  different_even: false,
  show_document_title: false,
  generated: [],
};

test('a dragged margin keeps to its steps, its limits and room for text', () => {
  assert.equal(draggedMargin(body, 'left', 3.2, 'cm'), 23);
  assert.equal(draggedMargin(body, 'left', -40, 'cm'), 5);
  assert.equal(draggedMargin(body, 'left', 100, 'cm'), 80);
  assert.equal(draggedMargin(body, 'left', 5, 'inch'), 25.4);
  const small = { ...body, paper: { custom: { width_mm: 80, height_mm: 120 } } };
  assert.equal(draggedMargin(small, 'left', 50, 'mm'), 28);
});

test('the margin on a side of the paper, when facing pages mirror', () => {
  const mirrored = { ...body, mirror_margins: true };
  assert.deepEqual(['left', 'right', 'top'].map((s) => marginKey(body, s, 1)), ['left', 'right', 'top']);
  assert.deepEqual(['left', 'right'].map((s) => marginKey(mirrored, s, 0)), ['left', 'right']);
  assert.deepEqual(['left', 'right', 'bottom'].map((s) => marginKey(mirrored, s, 1)), ['right', 'left', 'bottom']);
  const boundRight = { ...mirrored, binding: { width_mm: 5, side: 'right' } };
  assert.deepEqual(['left', 'right'].map((s) => marginKey(boundRight, s, 0)), ['right', 'left']);
});
