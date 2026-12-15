// Part 4b-4c: New table from the document, and the Charts panel.
import { test, expect } from './fixtures.mjs';

// New table sits on the document ribbon's Insert tab.
async function openNewTable(page) {
  await page.click('#rtab-document-insert');
  await page.click('#ins-new-table');
}

async function newTable(page, name, paste) {
  await openNewTable(page);
  await expect(page.locator('#modal-calc-title')).toHaveText('New table');
  await page.fill('#cd-name', name);
  if (paste) await page.fill('#cd-paste', paste);
  await page.locator('#modal-calc').getByRole('button', { name: 'Create table' }).click();
  await expect(page.locator('#modal-calc')).toBeHidden();
}

test('New table from the document lands on its own sheet and opens in Calc', async ({ page, app }) => {
  await page.locator('#editor .doc-block').last().click();
  await newTable(page, 'Rates', 'Branch\tRate\nDhaka\t5\nSylhet\t7');
  await expect(page.locator('#toast-container')).toContainText('Made table Rates');

  // A second, blank table goes below the first on the same sheet.
  await newTable(page, 'Plan');
  const ov = await app.ipc({ cmd: 'calc_overview' });
  const rates = ov.tables.find((t) => t.name === 'Rates');
  const plan = ov.tables.find((t) => t.name === 'Plan');
  expect(rates.sheet).toBe('Document tables');
  expect(plan.sheet).toBe('Document tables');
  expect(plan.header_row).toBeGreaterThan(rates.header_row + rates.rows);

  // A bad name is refused and nothing is made.
  await openNewTable(page);
  await page.fill('#cd-name', 'Rates');
  await page.locator('#modal-calc').getByRole('button', { name: 'Create table' }).click();
  await expect(page.locator('#toast-container')).toContainText('Rates');
  await expect(page.locator('#modal-calc')).toBeVisible();
  await page.locator('#modal-calc').getByRole('button', { name: 'Cancel' }).click();
  await expect(page.locator('#modal-calc')).toBeHidden();

  // Open in Calc, then back to the same place in the document.
  const block = page.locator('#editor .embed-frame', { hasText: 'Rates' }).first();
  await block.getByRole('button', { name: 'Open in Calc' }).click();
  await expect(page.locator('#view-calc')).toBeVisible();
  await expect(page.locator('#calc-grid-container')).toContainText('Sylhet');
  await page.click('#btn-calc-back');
  await expect(page.locator('#view-document')).toBeVisible();
});

test('Charts panel: new, rename, duplicate, insert, go to, delete and undo', async ({ page, app }) => {
  await page.locator('#editor .doc-block').last().click();
  await newTable(page, 'Rates', 'Branch\tRate\nDhaka\t5\nSylhet\t7');

  await app.workspace('charts');
  await expect(page.locator('#charts-count')).toHaveText('0');

  // New chart from the panel is saved, not placed.
  await page.click('#btn-charts-new');
  await expect(page.locator('#chart-creator-drawer')).toBeVisible();
  await expect(page.locator('#cc-submit-btn')).toHaveText('Save chart');
  await expect(page.locator('#cc-live-preview img')).toBeVisible();
  await page.fill('#cc-title', 'Rates by branch');
  await page.click('#cc-submit-btn');
  await expect(page.locator('#chart-creator-drawer')).toBeHidden();
  await expect(page.locator('#charts-count')).toHaveText('1');
  await expect(page.locator('#charts-list')).toContainText('Not placed yet');
  await expect(page.locator('#charts-preview img')).toBeVisible();
  await expect(page.locator('#charts-details')).toContainText('Calc table Rates');

  // Rename, then undo it (Undo button) and redo it (Ctrl+Y) on the panel.
  await page.click('#btn-chart-rename');
  await page.fill('#prompt-input', 'Branch rates');
  await page.click('#prompt-ok');
  await expect(page.locator('#charts-heading')).toHaveText('Branch rates');
  await page.click('#btn-undo');
  await expect(page.locator('#charts-heading')).toHaveText('Rates by branch');
  await page.locator('#charts-list .chart-item').first().click();
  await page.keyboard.press('Control+y');
  await expect(page.locator('#charts-heading')).toHaveText('Branch rates');

  // Duplicate selects the copy.
  await page.click('#btn-chart-duplicate');
  await expect(page.locator('#charts-count')).toHaveText('2');
  await expect(page.locator('#charts-heading')).toHaveText('Branch rates (copy)');

  // Insert puts it in the document; Go to finds it.
  await page.click('#btn-chart-insert');
  await expect(page.locator('#view-document')).toBeVisible();
  await expect(page.locator('#editor img[data-chart]')).toHaveCount(1);
  await app.workspace('charts');
  await expect(page.locator('#charts-list')).toContainText('In the document');
  await page.click('#btn-chart-goto');
  await expect(page.locator('#view-document')).toBeVisible();

  // Deleting a placed chart removes it from the document too, in one undo step.
  await app.workspace('charts');
  await page.locator('#charts-list .chart-item', { hasText: 'Branch rates (copy)' }).click();
  await page.click('#btn-chart-delete');
  await page.locator('#modal-calc').getByRole('button', { name: 'Delete chart and remove from document' }).click();
  await expect(page.locator('#charts-count')).toHaveText('1');
  await app.workspace('document');
  await expect(page.locator('#editor img[data-chart]')).toHaveCount(0);
  await app.workspace('charts');
  await page.keyboard.press('Control+z');
  await expect(page.locator('#charts-count')).toHaveText('2');
  await app.workspace('document');
  await expect(page.locator('#editor img[data-chart]')).toHaveCount(1);
});
