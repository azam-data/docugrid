import { writeFileSync, readFileSync, existsSync } from 'node:fs';
import path from 'node:path';
import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

async function saveAs(page, app, file) {
  await app.pick('save', file);
  await page.click('#btn-save-as');
  await expect(page.locator('#doc-file-name')).toHaveText(path.basename(file));
}

async function openFile(page, app, file) {
  await app.pick('open', file);
  await page.click('#btn-open');
}

test('the Trust Banner holds linked files back until allowed', async ({ page, app }) => {
  const csv = path.join(app.scratch, 'deposits.csv');
  writeFileSync(csv, 'Branch,Amount\nDhaka,120\nKhulna,60\n');
  await app.workspace('data');
  await app.pick('open', csv);
  await page.click('[data-add-source="csv"]');
  await page.locator('#modal-data-card .modal-footer button', { hasText: 'Add file' }).click();
  await expect(page.locator('#duckdb-grid-container')).toContainText('Khulna');

  const report = path.join(app.scratch, 'linked.dgd');
  await saveAs(page, app, report);
  await page.click('#btn-new');
  await openFile(page, app, report);

  await expect(page.locator('#trust-banner')).toBeVisible();
  await expect(page.locator('#trust-banner-text')).toContainText('deposits.csv');
  await expect(page.locator('#btn-refresh-data')).toBeDisabled();
  await app.workspace('data');
  await expect(page.locator('#duckdb-row-header')).toContainText('Waiting to be allowed');
  await expect(page.locator('#duckdb-grid-container')).not.toContainText('Khulna');
  const blocked = await app.ipc({ cmd: 'data_preview', pipeline: 'view1', offset: 0 });
  expect(blocked.kind).toBe('error');

  await page.click('#btn-trust-review');
  await expect(page.locator('#modal-trust')).toBeVisible();
  await expect(page.locator('#trust-list')).toContainText('deposits.csv');
  await page.click('#trust-approve-all');
  await expect(page.locator('#trust-banner')).toBeHidden();
  await app.workspace('document');
  await app.workspace('data');
  await expect(page.locator('#duckdb-grid-container')).toContainText('Khulna');
});

test('protect, save, and unlock with the passphrase', async ({ page, app }) => {
  await page.click('#editor .doc-block');
  await page.keyboard.type('Board paper: confidential');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Board paper: confidential']);

  await page.click('#btn-security');
  await page.click('#security-protect');
  await expect(page.locator('#modal-protect')).toBeVisible();
  await page.fill('#pq-passphrase', 'password1');
  await expect(page.locator('#btn-apply-pq')).toBeDisabled();
  await page.click('#pq-generate');
  await expect(page.locator('#btn-apply-pq')).toBeEnabled();
  const passphrase = await page.inputValue('#pq-passphrase');
  expect(passphrase.split('-').length).toBeGreaterThanOrEqual(8);
  await page.click('#btn-apply-pq');
  await expect(page.locator('#modal-protect')).toBeHidden();
  await expect(page.locator('#lock-label')).toHaveText('Protected');

  const report = path.join(app.scratch, 'board.dgd');
  await saveAs(page, app, report);
  expect(readFileSync(report).includes(Buffer.from('confidential'))).toBe(false);

  await page.click('#btn-new');
  await expect(page.locator('#editor')).not.toContainText('confidential');
  await openFile(page, app, report);
  await expect(page.locator('#modal-unlock')).toBeVisible();
  await expect(page.locator('#unlock-file')).toHaveText('board.dgd');
  await page.fill('#unlock-pass', 'not the passphrase at all');
  await page.click('#unlock-ok');
  await expect(page.locator('#unlock-error')).not.toHaveText(/^$|Unlocking/);
  await expect(page.locator('#modal-unlock')).toBeVisible();
  await page.fill('#unlock-pass', passphrase);
  await page.click('#unlock-ok');
  await expect(page.locator('#modal-unlock')).toBeHidden();
  await expect(page.locator('#editor')).toContainText('Board paper: confidential');
  await expect(page.locator('#lock-label')).toHaveText('Protected');
});

test('Publish previews pages and exports a PDF', async ({ page, app }) => {
  await page.click('#editor .doc-block');
  await page.keyboard.type('Annual report 2026');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Annual report 2026']);
  await app.workspace('publish');
  await expect(page.locator('#pdf-preview-canvas img').first()).toBeVisible();
  const pdf = path.join(app.scratch, 'annual.pdf');
  await app.pick('save', pdf);
  await page.click('#btn-export');
  await expect(page.locator('#export-status')).toContainText('Saved annual.pdf', { timeout: 60_000 });
  expect(existsSync(pdf)).toBe(true);
  expect(readFileSync(pdf).subarray(0, 5).toString()).toBe('%PDF-');

  // Starting a layer switched off redraws the pages without it.
  await page.uncheck('#publish-layers input[data-layer="text"]');
  await expect(page.locator('#pdf-preview-canvas img').first()).toBeVisible();

  const docx = path.join(app.scratch, 'annual.docx');
  await app.pick('save', docx);
  await page.click('#btn-export-docx');
  await expect(page.locator('#export-status')).toContainText('Saved annual.docx', { timeout: 60_000 });
  expect(readFileSync(docx).subarray(0, 2).toString()).toBe('PK');
});
