// Page view part 1: each section is a page sheet at its Master Page's
// paper size and margins, with the running header and footer drawn on it,
// and a section with page columns can have a line between the columns.
import { test, expect, coreDocument } from './fixtures.mjs';

const sheet = '#editor .doc-section.sheet';

test('a section is drawn as an A4 sheet with its header and footer', async ({ page, app }) => {
  await expect(page.locator(sheet)).toHaveCount(1);

  // A4 portrait at real size: 210 mm is about 794 px wide.
  const box = await page.locator(sheet).boundingBox();
  expect(box.width).toBeGreaterThan(780);
  expect(box.width).toBeLessThan(805);
  expect(box.height).toBeGreaterThan(1100);

  // The body Master Page: document title in the header, page number in the footer.
  await page.fill('#paper-title', 'Quarterly Review');
  await page.locator('#paper-title').press('Tab');
  await expect.poll(async () => (await coreDocument(app)).title).toBe('Quarterly Review');
  await expect(page.locator(`${sheet} .sheet-header`)).toContainText('Quarterly Review');
  await expect(page.locator(`${sheet} .sheet-footer .sheet-field`)).toHaveText('1');

  // The header and footer are drawn, not typed into.
  await expect(page.locator(`${sheet} .sheet-header`)).toHaveAttribute('contenteditable', 'false');
  await page.click(`${sheet} .doc-block`);
  await page.keyboard.type('Deposits grew.');
  await expect.poll(async () => (await coreDocument(app)).sections[0].blocks.length).toBe(1);
  await expect(page.locator(`${sheet} .sheet-header`)).not.toContainText('Deposits');
});

test('a line between page columns is saved in the file and drawn in the editor', async ({ page, app }) => {
  await page.click(`${sheet} .doc-block`);
  await page.keyboard.type('Deposits grew.');
  await page.click('#rtab-document-layout');
  await page.locator('#rpane-document-layout .rb[data-label="Columns"]').click();
  await expect(page.locator('#popover-columns')).toBeVisible();
  await page.fill('#columns-gap', '10');
  await page.locator('#popover-columns [data-columns="2"]').click();
  await expect.poll(async () => (await coreDocument(app)).sections[0].columns).toEqual({ count: 2, gap_mm: 10 });
  await expect(page.locator(sheet)).not.toHaveAttribute('data-col-line', /./);

  // Tick the line: the file keeps it, and the sheet's columns get a rule.
  await page.locator('#rpane-document-layout .rb[data-label="Columns"]').click();
  await expect(page.locator('#popover-columns')).toBeVisible();
  await page.check('#columns-line');
  await expect
    .poll(async () => (await coreDocument(app)).sections[0].columns)
    .toEqual({ count: 2, gap_mm: 10, line: true });
  await expect(page.locator(sheet)).toHaveAttribute('data-col-line', '1');
  const rule = await page
    .locator(`${sheet} > .sheet-body`)
    .evaluate((el) => getComputedStyle(el).columnRuleStyle);
  expect(rule).toBe('solid');

  // Undo takes the line off again.
  await page.click('#btn-undo');
  await expect.poll(async () => (await coreDocument(app)).sections[0].columns).toEqual({ count: 2, gap_mm: 10 });
  await expect(page.locator(sheet)).not.toHaveAttribute('data-col-line', /./);
});
