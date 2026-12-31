import test from 'node:test';
import assert from 'node:assert/strict';
import { allTicked, atShare, clickSpot, linedUpText, offers, readySpots, spotStep, ticksNeeded } from '../../src/signbackmodel.js';

const marks = { lined_up_by: 'marks', marks_found: 3, tamper: false };
const print = { lined_up_by: 'content', marks_found: 0, tamper: true };

test('a content check never speaks of marks', () => {
  assert.equal(linedUpText(marks), '3 of 4 marks');
  assert.equal(linedUpText(print), 'lined up by its print');
});

test('saving needs a tick for each thing to look at', () => {
  assert.deepEqual(ticksNeeded([marks], { digital_signatures: 0 }), { findings: false, weaker: false, signature: false });
  const needed = ticksNeeded([marks, print], { digital_signatures: 1 });
  assert.deepEqual(needed, { findings: true, weaker: true, signature: true });
  assert.equal(allTicked(needed, { findings: true, weaker: false, signature: true }), false);
  assert.equal(allTicked(needed, { findings: true, weaker: true, signature: true }), true);
});

test('a refused scan is offered another way, without picking it again', () => {
  assert.deepEqual(offers({ message: 'no' }, null), []);
  assert.deepEqual(offers({ alike_pages: [3, 4] }, null), [
    { text: 'Page 3', args: { page: 3, again: true } },
    { text: 'Page 4', args: { page: 4, again: true } },
  ]);
  assert.deepEqual(offers({ line_up: 'content' }, null)[0].args, { line_up: 'content', again: true });
  assert.deepEqual(offers({ line_up: 'content' }, 2)[0].args, { line_up: 'content', again: true, page: 2 });
});

test('a scan refused for its print can be lined up by hand', () => {
  assert.deepEqual(offers({ by_hand: true, line_up: 'content' }, null).map((o) => o.text), ['Line up by its print', 'Line it up by hand']);
  assert.equal(offers({ by_hand: true }, null)[0].hand, true);
  assert.equal(linedUpText({ lined_up_by: 'content', spots_by_hand: 3 }), 'lined up by 3 spots and its print');
});

test('spots are matched page first, then scan, three or four of them', () => {
  let spots = [];
  assert.match(spotStep(spots), /3 more needed/);
  spots = clickSpot(spots, 'scan', 5, 5);
  assert.deepEqual(spots, [], 'the scan waits for a spot on the page');
  spots = clickSpot(spots, 'page', 20, 30);
  spots = clickSpot(spots, 'page', 21, 31);
  assert.equal(spots.length, 1, 'a second click on the page moves the waiting spot');
  assert.match(spotStep(spots), /same place on the scan \(spot 1\)/);
  spots = clickSpot(spots, 'scan', 100.4, 200.6);
  spots = clickSpot(clickSpot(spots, 'page', 180, 30), 'scan', 1800, 210);
  assert.equal(readySpots(spots), null);
  spots = clickSpot(clickSpot(spots, 'page', 20.04, 270), 'scan', 110, 2700);
  assert.deepEqual(readySpots(spots)[0], { page_x_mm: 21, page_y_mm: 31, scan_x: 100, scan_y: 201 });
  spots = clickSpot(spots, 'page', 180, 270);
  assert.equal(readySpots(spots), null, 'not while a spot waits for the scan');
  spots = clickSpot(clickSpot(spots, 'scan', 1790, 2690), 'page', 100, 100);
  assert.equal(spots.length, 4, 'no fifth spot');
  assert.equal(readySpots(spots).length, 4);
  assert.deepEqual(atShare(0.5, 1.2, 210, 297), [105, 297]);
});
