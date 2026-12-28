// Phase 11 part 4: the page thumbnails panel, two pages side by side and
// the recent reports.
import path from 'node:path';
import { test, expect, coreDocument, fillReport } from './fixtures.mjs';

test.use({ startEditor: 'pages' });

/** Five pages of one paragraph each, shown on the pages. */
async function fivePages(page, app) {
  const blocks = [];
  for (let n = 1; n <= 5; n += 1) {
    blocks.push({ id: `p${n}`, content: { type: 'paragraph', inlines: [{ type: 'text', text: `Page number ${n}` }] } });
    if (n < 5) blocks.push({ id: `b${n}`, content: { type: 'page_break' } });
  }
  await fillReport(app, page, blocks);
  await expect(page.locator('.live-page-img')).toHaveCount(5);
}

const view = async (page, button) => {
  await page.click('#rtab-document-view');
  await page.click(button);
};

test('thumbnails show every page and jump to one', async ({ page, app }) => {
  await fivePages(page, app);
  await view(page, '#btn-thumbs');
  const thumbs = page.locator('#thumb-list .thumb');
  await expect(thumbs).toHaveCount(5);
  await expect(page.locator('#thumbs-count')).toHaveText('5');
  await expect(thumbs.nth(0).locator('img')).toHaveAttribute('src', /^blob:/);
  await expect(thumbs.nth(0)).toHaveAttribute('aria-selected', 'true');

  await thumbs.nth(3).click();
  await expect(thumbs.nth(3)).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('.live-page').nth(3)).toBeInViewport({ ratio: 0.3 });
  await page.keyboard.press('ArrowDown');
  await expect(thumbs.nth(4)).toBeFocused();
  await expect(page.locator('.live-page').nth(4)).toBeInViewport({ ratio: 0.3 });
  await page.keyboard.press('Home');
  await expect(page.locator('.live-page').nth(0)).toBeInViewport({ ratio: 0.3 });

  // Scrolling the pages moves the mark.
  await page.locator('#page-editor').evaluate((el) => el.scrollTo(0, el.scrollHeight));
  await expect(thumbs.nth(4)).toHaveAttribute('aria-selected', 'true');

  // The panel goes with the pages, and comes back with them.
  await view(page, '#btn-view-classic');
  await expect(page.locator('#page-thumbs')).toBeHidden();
  await view(page, '#btn-view-pages');
  await expect(page.locator('#page-thumbs')).toBeVisible();
  await page.click('#thumbs-close');
  await expect(page.locator('#page-thumbs')).toBeHidden();
});

test('Ctrl+G goes to a page or a heading, and typing goes on there', async ({ page, app }) => {
  const blocks = [1, 2, 3, 4].flatMap((n) => [
    { id: `h${n}`, content: { type: 'heading', level: 1, inlines: [{ type: 'text', text: `Part ${n}` }] } },
    { id: `p${n}`, content: { type: 'paragraph', inlines: [{ type: 'text', text: `Words of ${n}` }] } },
    ...(n < 4 ? [{ id: `b${n}`, content: { type: 'page_break' } }] : []),
  ]);
  await fillReport(app, page, blocks);
  await expect(page.locator('.live-page-img')).toHaveCount(4);

  await page.keyboard.press('Control+g');
  await expect(page.locator('#goto-list .pick-row')).toHaveCount(4);
  await page.keyboard.type('3');
  await page.keyboard.press('Enter');
  await expect(page.locator('#goto-bar')).toBeHidden();
  await expect(page.locator('.live-page').nth(2)).toBeInViewport({ ratio: 0.3 });
  await expect(page.locator('.live-page').nth(2).locator('.live-caret')).toBeVisible();

  await page.keyboard.press('Control+g');
  await page.keyboard.type('part 4');
  await page.keyboard.press('Enter');
  await expect(page.locator('.live-page').nth(3).locator('.live-caret')).toBeVisible();
  await page.keyboard.type('New ');
  await expect.poll(async () => JSON.stringify(await coreDocument(app))).toContain('New Part 4');

  // The header of the page on show, from the ribbon.
  await page.click('#rtab-document-insert');
  await page.click('#rpane-document-insert [data-label="Header and footer"]');
  await page.click('#pop-menu button:has-text("Footer of this page")');
  await expect(page.locator('.page-running-box')).toBeInViewport({ ratio: 1 });
  await page.keyboard.press('Escape');
  await expect(page.locator('.page-running-box')).toHaveCount(0);
});

test('two pages side by side take clicks on both', async ({ page, app }) => {
  await fivePages(page, app);
  await view(page, '#btn-two-pages');
  const box = (n) => page.locator('.live-page').nth(n).boundingBox();
  const [one, two, three] = [await box(0), await box(1), await box(2)];
  expect(two.y).toBeCloseTo(one.y, 0);
  expect(two.x).toBeGreaterThan(one.x + one.width);
  expect(three.y).toBeGreaterThan(one.y + one.height);
  const editor = await page.locator('#page-editor').boundingBox();
  expect(two.x + two.width).toBeLessThanOrEqual(editor.x + editor.width);

  // A click on the right page types there.
  await page.mouse.click(two.x + two.width / 4, two.y + two.height * 0.12);
  await page.keyboard.press('End');
  await page.keyboard.type('!');
  await expect.poll(async () => JSON.stringify(await coreDocument(app))).toContain('Page number 2!');

  await page.click('#btn-two-pages');
  expect((await box(0)).width).toBeCloseTo(794, -1);
  await expect(page.locator('#page-zoom')).toHaveValue('100');
});

test('recent reports open from the empty page and the menu', async ({ page, app }) => {
  await expect(page.locator('.start-recent')).toBeHidden();
  for (const name of ['Board.dgd', 'Monthly.dgd']) {
    await app.pick('save', path.join(app.scratch, name));
    await page.click('#btn-save-as');
    await expect(page.locator('#doc-file-name')).toHaveText(name);
  }
  await page.click('#btn-new');
  const files = page.locator('.start-file');
  await expect(files).toHaveCount(2);
  await expect(files.nth(0)).toContainText('Monthly.dgd');
  await expect(files.nth(0)).toContainText('Today');
  await page.click('.start-row:nth-of-type(1) .start-forget');
  await expect(files).toHaveCount(1);
  await files.nth(0).click();
  await expect(page.locator('#doc-file-name')).toHaveText('Board.dgd');

  await page.click('#btn-recent');
  await expect(page.locator('#pop-menu button')).toHaveText(['Board.dgd', 'Clear this list']);
  await page.click('#pop-menu >> text=Clear this list');
  await page.click('#btn-recent');
  await expect(page.locator('#pop-menu button')).toHaveText(['No recent reports yet']);
});
