// Phase TC session 2: insertions and deletions while changes are tracked.
import { test, expect, coreDocument } from './fixtures.mjs';

test('typing and deleting are tracked under the user’s name', async ({ page, app }) => {
  const editor = page.locator('#editor .ProseMirror');
  await editor.click();
  await page.keyboard.type('Net income fell');
  await page.keyboard.press('Control+Shift+E');
  await page.fill('#cd-name', 'Rana');
  await page.click('#modal-calc button:has-text("Save")');
  await expect(page.locator('#btn-track')).toHaveAttribute('aria-pressed', 'true');

  await editor.click();
  await page.keyboard.press('Control+End');
  for (let i = 0; i < 4; i += 1) await page.keyboard.press('Backspace');
  await expect(page.locator('.pm-editor .change-out')).toHaveText('fell');
  await page.keyboard.press('Control+End');
  await page.keyboard.type('rosee');
  await page.keyboard.press('Backspace');
  await expect(page.locator('.pm-editor .change-in')).toHaveText('rose');

  const pieces = async () => {
    const { inlines } = (await coreDocument(app)).sections[0].blocks[0].content;
    return inlines.map((i) => [i.text, i.marks?.track?.deleted?.author ?? null, i.marks?.track?.inserted?.author ?? null]);
  };
  await expect.poll(pieces).toEqual([['Net income ', null, null], ['fell', 'Rana', null], ['rose', null, 'Rana']]);
});
