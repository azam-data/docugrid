// A new, empty report, from the window as it opens: real keys, nothing
// prepared. Typing goes on its page from the first key, never into the
// classic editor.
import { test, expect, coreDocument, blockTexts, fillReport } from './fixtures.mjs';

test.use({ startEditor: 'pages' });

const texts = async (app) => blockTexts(await coreDocument(app));
const caret = (page) => page.locator('#live-pages .live-page[data-page="0"] .live-caret');

async function stillOnPages(page) {
  await expect(page.locator('#page-editor')).toBeVisible();
  await expect(page.locator('#classic-editor')).toBeHidden();
}

test('the first keys go onto the page, with no click and no wait', async ({ page, app }) => {
  await page.keyboard.type('Hello');
  await expect.poll(() => texts(app)).toEqual(['Hello']);
  await expect(caret(page)).toBeVisible();
  await stillOnPages(page);
});

test('a new report shows a blinking caret and takes Enter, Tab, Bangla and formatting', async ({ page, app }) => {
  await expect(caret(page)).toBeVisible({ timeout: 30_000 });
  await expect(caret(page)).toHaveClass(/blink/);
  await expect(page.locator('#btn-undo')).toBeDisabled();

  // The first line stays when Enter is the first key.
  await page.keyboard.press('Enter');
  await expect.poll(() => texts(app)).toEqual(['', '']);
  await page.keyboard.press('Tab');
  await page.keyboard.insertText('আমি');
  await expect.poll(async () => (await texts(app)).at(-1)).toContain('আমি');
  await stillOnPages(page);

  // New, from its button: the caret and the keyboard are there again. A
  // ribbon tab or button pressed first leaves the keyboard on the page.
  await page.click('#btn-new');
  await page.click('#confirm-ok');
  await expect.poll(() => texts(app)).toEqual(['']);
  await expect(caret(page)).toBeVisible();
  await page.click('#rtab-document-layout');
  await page.click('#rtab-document-home');
  await page.click('#fmt-bold');
  await page.keyboard.type('Bold');
  const first = async () => (await coreDocument(app)).sections[0].blocks[0]?.content;
  await expect.poll(async () => (await first())?.inlines).toEqual([{ type: 'text', text: 'Bold', marks: { bold: true } }]);

  // All of it deleted: the page takes text again, and a style.
  await page.keyboard.press('Control+a');
  await page.keyboard.press('Backspace');
  await expect.poll(() => texts(app)).toEqual(['']);
  await expect(caret(page)).toBeVisible();
  await page.selectOption('#fmt-style', 'h1');
  await page.keyboard.type('Title');
  await expect.poll(async () => (await first())?.type).toBe('heading');
  await expect.poll(() => texts(app)).toEqual(['Title']);
  await stillOnPages(page);
});

test('a click anywhere on the empty page, then a paste', async ({ page, app }) => {
  await expect(caret(page)).toBeVisible({ timeout: 30_000 });
  const box = await page.locator('#live-pages .live-page').boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + 400);
  await page.locator('#page-input').evaluate((el) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData('text/plain', 'Pasted');
    el.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }));
  });
  await page.keyboard.type('!');
  await expect.poll(() => texts(app)).toEqual(['Pasted!']);
  await stillOnPages(page);
});

test('the note of a hand-over to the classic editor is a bar above the report', async ({ page, app }) => {
  // Nothing on the pages takes text here, so a key opens the classic editor.
  const [empty] = (await coreDocument(app)).sections[0].blocks;
  await app.ipc({ cmd: 'edit', label: 'Clear', commands: [{ op: 'remove_block', block: empty.id }] });
  await fillReport(app, page, [{ id: 'eq', content: { type: 'equation', latex: 'x' } }]);
  await page.locator('#page-input').focus();
  await page.keyboard.press('Enter');
  const note = page.locator('#back-to-pages');
  await expect(note).toBeVisible();
  const [bar, paper] = [await note.boundingBox(), await page.locator('#paper-editor').boundingBox()];
  expect(bar.height).toBeLessThan(60);
  expect(bar.y + bar.height).toBeLessThanOrEqual(paper.y);
});
