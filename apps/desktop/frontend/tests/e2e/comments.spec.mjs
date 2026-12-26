// Phase TC session 1: comments on words, from the Review tab.
import { test, expect, coreDocument } from './fixtures.mjs';

const card = (page) => page.locator('.comment-card');

test('a comment is written, answered, resolved and deleted', async ({ page, app }) => {
  await page.locator('#editor .ProseMirror').click();
  await page.keyboard.type('Net income fell');
  await page.keyboard.press('Control+Shift+ArrowLeft');
  await page.keyboard.press('Control+Alt+m');
  await page.locator('.comment-form textarea').fill('Since when?');
  await page.locator('.comment-form input').fill('Human');
  await page.keyboard.press('Enter');
  await expect(card(page)).toContainText('Since when?');
  await expect(page.locator('.pm-editor .comment-on')).toHaveText('fell');

  // The card stands at the height of its words.
  const top = async (selector) => (await page.locator(selector).boundingBox()).y;
  expect(Math.abs((await top('.comment-card')) - (await top('.pm-editor .comment-on')))).toBeLessThan(12);

  await page.click('.comment-card button:has-text("Reply")');
  await page.locator('.comment-form textarea').fill('Since May');
  await page.keyboard.press('Control+Enter');
  await expect(page.locator('.comment-reply')).toContainText('Since May');

  await page.click('.comment-card button:has-text("Resolve")');
  await expect(card(page)).toHaveCount(0);
  await expect.poll(async () => (await coreDocument(app)).comments[0].resolved).toBe(true);
  await page.click('#btn-undo');
  await expect(card(page)).toHaveCount(1);
  await card(page).click();
  await page.click('.comment-card button:has-text("Delete")');
  await expect(card(page)).toHaveCount(0);
  await expect.poll(async () => (await coreDocument(app)).comments).toBeUndefined();
});
