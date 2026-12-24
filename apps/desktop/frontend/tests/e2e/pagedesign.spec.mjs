// Phase WP: Page design on the Layout tab, and the print shop preset.
import { test, expect, coreDocument, fillReport } from './fixtures.mjs';

const looks = async (app) => (await app.ipc({ cmd: 'document' })).state.page_looks;

async function openDesign(page) {
  await page.click('#ribbon [role="tab"]:has-text("Layout")');
  await page.click('#ribbon .rb[data-label="Page design"]');
  await expect(page.locator('#modal-calc-title')).toHaveText('Page design');
}

test('a border goes on this master page and a watermark on all', async ({ page, app }) => {
  await fillReport(app, page, [{ id: 'p1', content: { type: 'paragraph', inlines: [{ type: 'text', text: 'Body' }] } }]);
  const key = (await coreDocument(app)).sections[0].master_page;
  await openDesign(page);
  await expect(page.locator('#pd-text')).toBeHidden();
  await page.selectOption('#pd-mark', 'words');
  await expect(page.locator('#pd-text')).toHaveValue('DRAFT');
  await page.check('#pd-all-watermark');
  await page.selectOption('#pd-line', 'double');
  await page.fill('#pd-distance', '1');
  await expect(page.locator('#pd-wrong')).toContainText('3 to 40 mm');
  await page.fill('#pd-distance', '8');
  await page.click('#modal-calc .btn-primary');
  await expect.poll(async () => (await looks(app))[key].border?.style).toBe('double');
  const all = await looks(app);
  expect(all.cover.watermark.text).toBe('DRAFT');
  expect(all.cover.border).toBe(null);

  await openDesign(page);
  await expect(page.locator('#pd-all-watermark')).toBeChecked();
  await page.click('#modal-calc .btn-subtle:has-text("Cancel")');
  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await looks(app)).cover.watermark).toBe(null);
});

test('a print shop’s copy goes without sign-back marks', async ({ page, app }) => {
  await app.workspace('publish');
  await page.selectOption('#select-pdf-preset', 'print_shop');
  await expect(page.locator('#print-shop-note')).toBeVisible();
  await expect(page.locator('#chk-signback-marks')).toBeDisabled();
});
