// Phase 12: styles of the report's own, from the Styles window and the
// style box, on the pages.
import { test, expect, coreDocument, fillReport } from './fixtures.mjs';

const paragraph = (id, text) => ({ id, content: { type: 'paragraph', inlines: [{ type: 'text', text }] } });
const formats = async (app) => (await coreDocument(app)).sections[0].blocks.map((b) => b.format ?? null);

test.use({ startEditor: 'pages' });

test('a style is made, given to paragraphs, changed and deleted', async ({ page, app }) => {
  await fillReport(app, page, [paragraph('p1', 'One'), paragraph('p2', 'Two')]);
  await expect(page.locator('.live-page-img').first()).toHaveAttribute('src', /blob:/);
  await page.locator('#page-input').focus();
  await page.keyboard.press('Control+a');
  await page.click('#fmt-styles');
  await page.click('button:has-text("New style for paragraphs")');
  await page.fill('#os-name', 'Key message');
  await page.fill('#os-size', '15');
  await page.check('#os-bold');
  await page.click('button:has-text("Make it")');
  await expect.poll(() => formats(app)).toEqual(Array(3).fill({ style: 'key-message' }));
  await expect(page.locator('#fmt-style')).toHaveValue('own:key-message');

  await page.click('#fmt-styles');
  await page.click('.own-style-row button:has-text("Change…")');
  await page.fill('#os-name', 'Summary');
  await page.locator('#modal-calc-card').getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.locator('.own-style-name')).toHaveText('Summary');
  await page.click('.own-style-row button:has-text("Delete…")');
  await expect(page.locator('#modal-calc-card')).toContainText('3 texts use it');
  await page.locator('#modal-calc-card').getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(page.locator('#fmt-style option[value="own:key-message"]')).toHaveCount(0);
});
