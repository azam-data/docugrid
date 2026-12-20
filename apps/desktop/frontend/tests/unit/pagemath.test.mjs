import test from 'node:test';
import assert from 'node:assert/strict';
import { PX_PER_PT, toPoints, caretStyle, shadeStyle, boxesByPage, isTypingKey, pagesWanting } from '../../src/pagemath.js';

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
  assert.ok(k('Process'), 'an input method composing');
  assert.ok(!k('ArrowLeft') && !k('Home') && !k('F1') && !k('Shift') && !k('Escape'));
  assert.ok(!k('c', { ctrlKey: true }) && !k('a', { altKey: true }));
});

test('only missing or old page pictures are fetched, a few at a time', () => {
  const pages = [{ url: 'u' }, { url: null }, { url: 'u', stale: true }, { url: null, loading: true }, { url: null }];
  assert.deepEqual(pagesWanting(pages, [0, 1, 2, 3, 4]), [1, 2, 4]);
  assert.deepEqual(pagesWanting(pages, [4, 1], 1), [4]);
  assert.deepEqual(pagesWanting(pages, [9]), []);
});
