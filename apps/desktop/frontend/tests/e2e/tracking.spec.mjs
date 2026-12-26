// Phase TC sessions 2 to 6: edits while changes are tracked.
import { existsSync } from 'node:fs';
import path from 'node:path';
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

test('the review pane accepts and rejects, and the final text is only read', async ({ page, app }) => {
  const editor = page.locator('#editor .ProseMirror');
  await editor.click();
  await page.keyboard.type('Income fell');
  await page.keyboard.press('Control+Shift+E');
  await page.fill('#cd-name', 'Rana');
  await page.click('#modal-calc button:has-text("Save")');
  await expect(page.locator('#btn-track')).toHaveAttribute('aria-pressed', 'true');
  await editor.click();
  await page.keyboard.press('Control+End');
  for (let i = 0; i < 4; i += 1) await page.keyboard.press('Backspace');
  await page.keyboard.press('Control+End');
  await page.keyboard.type('rose');

  const text = async () => (await coreDocument(app)).sections[0].blocks[0].content.inlines.map((i) => i.text).join('');
  await expect.poll(text).toBe('Income fellrose');
  await page.locator('#btn-review').dispatchEvent('click');
  const cards = page.locator('.review-card');
  await expect(cards).toHaveCount(2);
  await expect(cards.first()).toContainText('fell');
  await cards.first().getByRole('button', { name: 'Accept' }).click();
  await expect(cards).toHaveCount(1);
  await expect(cards.first()).toHaveClass(/now/);
  await expect.poll(text).toBe('Income rose');

  await page.locator('#btn-final').dispatchEvent('click');
  await expect(page.locator('#final-note')).toBeVisible();
  await expect(page.locator('.live-page-img').first()).toBeVisible();
  await page.locator('.live-page').first().click();
  await page.keyboard.type('x');
  await page.click('#btn-final-off');
  await expect(page.locator('#final-note')).toBeHidden();
  expect(await text()).toBe('Income rose');

  await page.click('#review-reject-all');
  await expect(cards).toHaveCount(0);
  await expect.poll(text).toBe('Income ');
});

test('the PDF and the Word copy can have the changes', async ({ page, app }) => {
  await page.locator('#editor .ProseMirror').click();
  await page.keyboard.type('Income ');
  await app.workspace('publish');
  await expect(page.locator('#publish-changes')).toBeHidden();
  await app.workspace('document');
  await page.locator('#editor .ProseMirror').click();
  await page.keyboard.press('Control+End');
  await page.keyboard.press('Control+Shift+E');
  await page.fill('#cd-name', 'Rana');
  await page.click('#modal-calc button:has-text("Save")');
  await expect(page.locator('#btn-track')).toHaveAttribute('aria-pressed', 'true');
  await page.locator('#editor .ProseMirror').click();
  await page.keyboard.press('Control+End');
  await page.keyboard.type('rose');
  await expect.poll(async () => JSON.stringify(await coreDocument(app))).toContain('"inserted"');

  await app.workspace('publish');
  await expect(page.locator('#publish-changes')).toBeVisible();
  await expect(page.locator('#chk-pdf-changes')).not.toBeChecked();
  await expect(page.locator('#chk-docx-changes')).toBeChecked();
  for (const [button, file] of [['#btn-export', 'changes.pdf'], ['#btn-export-docx', 'changes.docx']]) {
    if (file.endsWith('pdf')) await page.check('#chk-pdf-changes');
    const at = path.join(app.scratch, file);
    await app.pick('save', at);
    await page.click(button);
    await expect(page.locator('#export-status')).toContainText(`Saved ${file}`, { timeout: 60_000 });
    await expect(page.locator('#publish-warnings')).toContainText('tracked changes');
    expect(existsSync(at)).toBe(true);
  }
});
