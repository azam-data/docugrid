// The equation box: buttons put its parts in, it is drawn as it is built,
// Tab goes through the empty boxes, and the search starts one with a part.
import { test, expect, coreDocument } from './fixtures.mjs';

const latexes = async (app) =>
  (await coreDocument(app)).sections
    .flatMap((s) => s.blocks)
    .filter((b) => b.content.type === 'equation')
    .map((b) => b.content.latex);

test('an equation is built with the buttons and drawn on the way', async ({ page, app }) => {
  const latex = page.locator('#math-latex');
  const status = page.locator('#math-status');
  await page.click('#editor .doc-section .doc-block');
  await page.click('#rtab-document-insert');
  await page.click('#ins-eq');
  await page.click('[data-tool="fraction"]');
  await expect(status).toContainText('2 boxes are still empty');
  await expect(page.locator('#math-image')).toBeVisible();
  const height = () => page.locator('#math-image').evaluate((el) => el.naturalHeight);
  await expect.poll(height).toBeGreaterThan(20);
  await page.click('[data-tool="words"]');
  await page.keyboard.type('Tier 1');
  await page.keyboard.press('Tab');
  await page.keyboard.type('RWA');
  await page.keyboard.press('Tab');
  await page.click('[data-tool="signs"]');
  await page.click('[data-piece="times"]');
  await page.keyboard.type('100');
  await expect(latex).toHaveValue('\\frac{\\text{Tier 1}}{RWA}\\times 100');
  await expect(status).toHaveText('Looks good.');

  // A button's change is one step to take back.
  await latex.selectText();
  await page.click('[data-tool="roots"]');
  await page.click('[data-piece="root"]');
  await expect(latex).toHaveValue('\\sqrt{\\frac{\\text{Tier 1}}{RWA}\\times 100}');
  await page.keyboard.press('Control+z');
  await expect(latex).toHaveValue('\\frac{\\text{Tier 1}}{RWA}\\times 100');

  await page.keyboard.press('Control+Enter');
  await expect(page.locator('#popover-math')).toBeHidden();
  await expect.poll(() => latexes(app)).toEqual(['\\frac{\\text{Tier 1}}{RWA}\\times 100']);
});

test('the box stays in a small window, with a matrix from the search', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await page.setViewportSize({ width: 1024, height: 576 });
  await page.click('#editor .doc-section .doc-block');
  await page.keyboard.press('Alt+q');
  await page.keyboard.type('matrix');
  await page.keyboard.press('Enter');
  await page.click('[data-kind="bmatrix"]');
  await page.click('.eq-size[title^="2 × 3"]');
  await expect(page.locator('#math-latex')).toHaveValue('\\begin{bmatrix} {} & {} & {} \\\\ {} & {} & {} \\end{bmatrix}');
  await expect(page.locator('#math-status')).toContainText('6 boxes');
  const box = await page.locator('#popover-math').boundingBox();
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.y + box.height).toBeLessThanOrEqual(576);

  // What can't be drawn keeps the last drawing, faded, and says why.
  await page.fill('#math-latex', '\\nosuchthing');
  await expect(page.locator('#math-status')).toHaveClass(/error/);
  await expect(page.locator('#math-drawing')).toHaveClass(/old/);
  await page.keyboard.press('Escape');
  await expect(page.locator('#popover-math')).toBeHidden();
});
