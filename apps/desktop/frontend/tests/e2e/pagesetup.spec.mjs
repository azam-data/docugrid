// Phase WP: Page setup on the Layout tab.
import { test, expect, coreDocument, fillReport } from './fixtures.mjs';

const paragraph = (id, text) => ({ id, content: { type: 'paragraph', inlines: [{ type: 'text', text }] } });
const looks = async (app) => (await app.ipc({ cmd: 'document' })).state.page_looks;

async function openSetup(page) {
  await page.click('#ribbon [role="tab"]:has-text("Layout")');
  await page.click('#ribbon .rb[data-label="Page setup"]');
  await expect(page.locator('#modal-calc-title')).toHaveText('Page setup');
}

test('a page is turned, bound and undone, and a section gets a page of its own', async ({ page, app }) => {
  await fillReport(app, page, [paragraph('p1', 'Body text')]);
  const key = (await coreDocument(app)).sections[0].master_page;
  await openSetup(page);
  await page.selectOption('#ps-orientation', 'landscape');
  await page.fill('#ps-binding', '10');
  await expect(page.locator('#ps-area')).toHaveText('Room for text: 243 × 163 mm.');
  await page.fill('#ps-top', '2');
  await expect(page.locator('#ps-area')).toHaveText('Margins must be 5 to 80 mm.');
  await page.fill('#ps-top', '25');
  await page.click('#modal-calc .btn-primary');
  await expect.poll(async () => (await looks(app))[key].width_mm).toBe(297);

  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await looks(app))[key].width_mm).toBe(210);
  await page.keyboard.press('Control+y');
  await expect.poll(async () => (await looks(app))[key].width_mm).toBe(297);

  await openSetup(page);
  await page.selectOption('#ps-apply', 'new');
  await expect(page.locator('#ps-name')).toHaveValue('Report Body 2');
  await page.selectOption('#ps-paper', 'custom');
  await page.fill('#ps-width', '176');
  await page.fill('#ps-height', '250');
  await page.click('#modal-calc .btn-primary');
  await expect.poll(async () => (await coreDocument(app)).sections[0].master_page).toBe('report-body-2');
  expect((await looks(app))['report-body-2'].setup.paper).toEqual({ custom: { width_mm: 176, height_mm: 250 } });
});
