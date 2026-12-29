import test from 'node:test';
import assert from 'node:assert/strict';
import { cropSide, dragCrop, frameAfter, kept, NO_CROP, pictureAfter, storedCrop, turnedSize, wholeTurn } from '../../src/picturemodel.js';

const plain = { crop: null, rotate: 0, border: null, width: null };

test('a crop handle cuts its sides, and leaves something of the picture', () => {
  assert.deepEqual(dragCrop(null, 'nw', 100.4, 250), { left: 100, top: 250, right: 0, bottom: 0 });
  assert.deepEqual(dragCrop({ ...NO_CROP, right: 300 }, 'e', 100, 50), { ...NO_CROP, right: 200 });
  assert.deepEqual(dragCrop({ ...NO_CROP, right: 300 }, 'w', 5000, 0), { ...NO_CROP, right: 300, left: 650 });
  assert.deepEqual(dragCrop(null, 's', 0, 80), NO_CROP);
  assert.deepEqual(cropSide(null, 'top', 1200), { ...NO_CROP, top: 950 });
  assert.equal(storedCrop(NO_CROP), null);
});

test('the crop moves over the picture as a whole, up to its edges', () => {
  const crop = { left: 100, top: 200, right: 300, bottom: 0 };
  assert.deepEqual(dragCrop(crop, 'move', 1000, -50), { left: 400, top: 150, right: 0, bottom: 50 });
  assert.deepEqual(kept(crop), { w: 0.6, h: 0.8 });
});

test('what a crop leaves keeps its size', () => {
  const half = { ...NO_CROP, right: 500 };
  assert.equal(pictureAfter({ ...plain, width: 60 }, { crop: half }).width, 30);
  assert.equal(pictureAfter(plain, { crop: half }, 80).width, 40);
  assert.equal(pictureAfter(plain, { crop: half }).width, null);
  assert.equal(pictureAfter({ ...plain, crop: half, width: 40 }, { crop: null }).width, 80);
  assert.deepEqual(pictureAfter(plain, { crop: { ...NO_CROP, top: 100 } }, 80), { ...plain, crop: { ...NO_CROP, top: 100 } });
  assert.equal(pictureAfter({ ...plain, width: 60 }, { rotate: 90 }, 60).width, 60);
});

test('angles go round', () => {
  assert.deepEqual([-90, 360, 449.6, 0].map(wholeTurn), [270, 0, 90, 0]);
});

test('a frame turns, crops and grows with its picture', () => {
  const frame = { id: 'f', rect: { x: 100, y: 200, w: 600, h: 400 }, content: {} };
  const own = { w: 600, h: 400 };
  const now = { ...plain, width: 100 };
  const turned = frameAfter(frame, now, { ...now, rotate: 90 }, own);
  assert.deepEqual(turned.rect, { x: 200, y: 100, w: 400, h: 600 }, 'round its middle');
  assert.deepEqual(frameAfter(turned, { ...now, rotate: 90 }, now, own).rect, frame.rect, 'and back');
  const crop = { left: 500, top: 0, right: 0, bottom: 250 };
  const cut = frameAfter(frame, now, { ...now, crop }, own);
  assert.deepEqual(cut.rect, { x: 400, y: 200, w: 300, h: 300 }, 'what is left stays where it was');
  assert.deepEqual(frameAfter(cut, { ...now, crop }, now, { w: 300, h: 300 }).rect, frame.rect);
  const line = { color: '#112233', width: 10 };
  assert.deepEqual(frameAfter({ ...frame, inset: 20, rect: { ...frame.rect, w: 640, h: 500 } }, now, { ...now, border: line }, own).rect, { x: 95, y: 195, w: 650, h: 510 });
  // Turned by a quarter, the top of the picture is at the right.
  const top = frameAfter(turned, { ...now, rotate: 90 }, { ...now, rotate: 90, crop: { ...NO_CROP, top: 500 } }, own);
  assert.deepEqual(top.rect, { x: 200, y: 100, w: 200, h: 600 });
  assert.equal(Math.round(turnedSize({ w: 100, h: 100 }, 45).w), 141);
});
