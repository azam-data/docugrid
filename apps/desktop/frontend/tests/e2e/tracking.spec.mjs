// Phase TC sessions 2 and 3: edits while changes are tracked.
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

test('Enter, a joined paragraph and bold are tracked', async ({ page, app }) => {
  const editor = page.locator('#editor .ProseMirror');
  await editor.click();
  await page.keyboard.type('One');
  await page.keyboard.press('Enter');
  await page.keyboard.type('two');
  await page.keyboard.press('Control+Shift+E');
  await page.fill('#cd-name', 'Rana');
  await page.click('#modal-calc button:has-text("Save")');
  await expect(page.locator('#btn-track')).toHaveAttribute('aria-pressed', 'true');

  await editor.click();
  await page.keyboard.press('Control+End');
  await page.keyboard.press('Enter');
  await expect(page.locator('.pm-editor p[data-track="in"]')).toHaveText('two');
  await page.keyboard.press('Backspace');
  await expect(page.locator('.pm-editor p[data-track="in"]')).toHaveCount(0);
  await page.keyboard.press('Home');
  await page.keyboard.press('Backspace');
  await expect(page.locator('.pm-editor p[data-track="out"]')).toHaveText('One');
  await page.keyboard.press('Shift+Home');
  await page.keyboard.press('Control+B');

  const first = async () => {
    const { track, content } = (await coreDocument(app)).sections[0].blocks[0];
    const { marks } = content.inlines[0];
    return [track?.deleted?.author, marks?.bold, marks?.formatted?.author, marks?.formatted?.was ?? {}];
  };
  await expect.poll(first).toEqual(['Rana', true, 'Rana', {}]);
  // In the author's colour, set by a style sheet that the CSP allows.
  await expect(page.locator('.pm-editor .change-look')).toHaveCSS('text-decoration-color', 'rgb(29, 78, 216)');
});
