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

test.describe('on the pages', () => {
  test.use({ startEditor: 'pages' });

  test('the first page and even pages have headers of their own, with a date', async ({ page, app }) => {
    const pages = [paragraph('p1', 'One'), { id: 'b1', content: { type: 'page_break' } }, paragraph('p2', 'Two')];
    await fillReport(app, page, pages);
    const key = (await coreDocument(app)).sections[0].master_page;
    await openSetup(page);
    await page.check('#ps-mirror');
    await expect(page.locator('label:has(#ps-left)')).toHaveText('Inside');
    await page.check('#ps-first');
    await page.check('#ps-even');
    await page.click('#modal-calc .btn-primary');
    await expect.poll(async () => (await looks(app))[key].mirror_margins).toBe(true);

    const sheet = page.locator('.live-page');
    await expect(sheet).toHaveCount(2);
    const box = page.locator('.page-running-box');
    await sheet.nth(0).dblclick({ position: { x: 200, y: 40 } });
    await expect(box.locator('strong')).toContainText('first page of each section');
    await box.locator('select').selectOption('{date:iso}');
    await expect(box.locator('input').first()).toHaveValue('{date:iso}');
    await box.locator('button:has-text("Done")').click();
    await expect.poll(async () => (await looks(app))[key].first_page.header.start).toEqual([{ type: 'date', style: 'iso' }]);

    await sheet.nth(1).dblclick({ position: { x: 200, y: 40 } });
    await expect(box.locator('strong')).toContainText('even pages');
    await page.keyboard.press('Escape');
  });
});
