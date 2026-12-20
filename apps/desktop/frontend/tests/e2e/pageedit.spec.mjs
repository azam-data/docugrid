// Phase 7 part 3: the page editor. The window opens on the real pages; a
// click puts a blinking caret on them, a selection is shaded across pages,
// a key carries the caret over to the classic editor, and View switches
// between the two. Part 4: the keyboard moves the caret, Shift selects and
// Ctrl+C copies.
import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

test.use({ startEditor: 'pages' });

const page1 = '#live-pages .live-page[data-page="0"]';
const page2 = '#live-pages .live-page[data-page="1"]';

/** Types a short report over two pages in the classic editor, then goes
 * back to the pages through the View tab. */
async function twoPageReport(page) {
  await page.click('#rtab-document-view');
  await page.click('#btn-view-classic');
  await expect(page.locator('#classic-editor')).toBeVisible();
  await page.click('#editor .doc-block');
  await page.keyboard.type('Funding stayed stable through the year.');
  await page.keyboard.press('Control+Enter');
  await page.keyboard.type('Second page text');
  await page.click('#rtab-document-view');
  await page.click('#btn-view-pages');
  await expect(page.locator('#page-editor')).toBeVisible();
  await expect(page.locator('#live-pages .live-page')).toHaveCount(2, { timeout: 30_000 });
  await expect(page.locator(`${page2} .live-page-img`)).toHaveAttribute('src', /^blob:/, { timeout: 30_000 });
}

/** Scrolls a page's top onto the screen and gives its box there. */
async function onScreen(page, selector) {
  await page.locator(selector).evaluate((el) => el.scrollIntoView({ block: 'start' }));
  return page.locator(selector).boundingBox();
}

test('the window opens on the pages, with the classic editor under View', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await expect(page.locator('#page-editor')).toBeVisible();
  await expect(page.locator('#classic-editor')).toBeHidden();
  await expect(page.locator('.live-blank-text')).toHaveText('This report is empty. Press any key to start writing.');
  await page.click('#rtab-document-view');
  await expect(page.locator('#btn-view-pages')).toHaveAttribute('aria-pressed', 'true');
  await page.click('#btn-view-classic');
  await expect(page.locator('#classic-editor')).toBeVisible();
  await expect(page.locator('#page-editor')).toBeHidden();
  await expect(page.locator('#btn-view-classic')).toHaveAttribute('aria-pressed', 'true');
});

test('a click puts a blinking caret on the page and a selection runs across pages', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await twoPageReport(page);

  // A click near the start of page 1's first line lands in its text (in
  // the middle of the page it would land after the short line's end).
  const box1 = await onScreen(page, page1);
  await page.mouse.click(box1.x + 130, box1.y + 110);
  const caret1 = page.locator(`${page1} .live-caret`);
  await expect(caret1).toBeVisible();
  await expect(caret1).toHaveClass(/blink/);

  // Shift+click on page 2 shades from the caret to there, on both pages,
  // and moves the caret to page 2.
  const box2 = await onScreen(page, page2);
  await page.keyboard.down('Shift');
  await page.mouse.click(box2.x + box2.width / 2, box2.y + 110);
  await page.keyboard.up('Shift');
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  await expect(caret1).toBeHidden();
  await expect(page.locator(`${page1} .live-shade-box`).first()).toBeVisible();
  await expect(page.locator(`${page2} .live-shade-box`).first()).toBeVisible();

  // Dragging on page 1 alone starts a new selection there.
  const again = await onScreen(page, page1);
  await page.mouse.move(again.x + 120, again.y + 110);
  await page.mouse.down();
  await page.mouse.move(again.x + 300, again.y + 112, { steps: 5 });
  await page.mouse.up();
  await expect(page.locator(`${page2} .live-shade-box`)).toHaveCount(0);
  await expect(page.locator(`${page1} .live-shade-box`).first()).toBeVisible();
});

test('a key carries the caret over to the classic editor and types there', async ({ page, app }) => {
  await twoPageReport(page);
  const box2 = await onScreen(page, page2);
  await page.mouse.click(box2.x + box2.width / 2, box2.y + 110);
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  await page.keyboard.press('X');
  await expect(page.locator('#classic-editor')).toBeVisible();
  await expect(page.locator('.toast').last()).toContainText('classic editor at the same place');
  await page.keyboard.type('Y');
  await expect.poll(async () => blockTexts(await coreDocument(app)).join('|')).toContain('Y');
  // Both keys went into the second page's paragraph, where the caret was.
  const texts = blockTexts(await coreDocument(app));
  expect(texts[0]).toBe('Funding stayed stable through the year.');
  const second = texts[texts.length - 1];
  expect(second).toContain('XY');
  expect(second.replace('XY', '')).toBe('Second page text');
});

test('the keyboard moves the caret, Shift selects and Ctrl+C copies', async ({ page, app }) => {
  await twoPageReport(page);
  const box1 = await onScreen(page, page1);
  await page.mouse.click(box1.x + 130, box1.y + 110);
  const caret1 = page.locator(`${page1} .live-caret`);
  await expect(caret1).toBeVisible();

  // Home, then Shift+End shades the first line, and Ctrl+C copies it.
  await page.keyboard.press('Home');
  await page.keyboard.press('Shift+End');
  await expect(page.locator(`${page1} .live-shade-box`).first()).toBeVisible();
  await page.keyboard.press('Control+c');
  await expect
    .poll(() => app.ipcBodies.some((b) => b.includes('"kind":"live_text"') && b.includes('"text":"Funding stayed stable through the year."')))
    .toBe(true);

  // Ctrl+End goes to the end of page 2's text; a key without Shift drops
  // the shading; Ctrl+Home comes back to page 1.
  await page.keyboard.press('Control+End');
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  await expect(caret1).toBeHidden();
  await expect(page.locator(`${page1} .live-shade-box`)).toHaveCount(0);
  await page.keyboard.press('ArrowLeft');
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  await page.keyboard.press('Control+Home');
  await expect(caret1).toBeVisible();
});
