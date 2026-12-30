// Part 6-6b: New from template asks for the fields and opens the report;
// a template with problems lists every one. Phase 12: the list of templates
// with their first pages, and fields of several lines. Phase 15: covers and flyers.
import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { test, expect, coreDocument } from './fixtures.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const memo = path.resolve(here, '../../../../../templates/internal-memo/internal-memo.json');

test('a report is made from a template with its fields filled in', async ({ page, app }) => {
  await app.pick('open', memo);
  await page.click('#btn-from-template');
  await page.click('#tpl-browse');
  await expect(page.locator('#tpl-title')).toHaveText('Internal memo');
  await expect(page.locator('#tpl-fields input')).toHaveCount(5);
  await expect(page.locator('#tpl-fields label.tpl-required')).toHaveCount(4);

  // A required field left empty is named, and nothing is made.
  await page.fill('#tpl-f-to', 'All branch managers');
  await page.click('#tpl-make');
  await expect(page.locator('#tpl-error')).toContainText('"From" is needed');
  await expect(page.locator('#modal-template')).toBeVisible();

  await page.fill('#tpl-f-from', 'Treasury Division');
  await page.fill('#tpl-f-date', '19 December 2026');
  await page.fill('#tpl-f-subject', 'Year-end cash limits');
  await page.click('#tpl-make');
  await expect(page.locator('#modal-template')).toBeHidden();
  await expect(page.locator('#editor')).toContainText('All branch managers');
  await expect(page.locator('#editor')).toContainText('[Copy to]');
  const doc = await coreDocument(app);
  expect(doc.title).toBe('Memo: Year-end cash limits');
  expect(doc.sections[0].master_page).toBe('memo');
});

test('a template is picked from the list, with an address of several lines', async ({ page, app }) => {
  await page.click('#btn-from-template');
  await expect(page.locator('.tpl-card')).toHaveCount(8);
  await expect(page.locator('.tpl-page img')).toHaveCount(8);
  await page.click('.tpl-card:has-text("Internal memo")');
  await expect(page.locator('#tpl-title')).toHaveText('Internal memo');
  await page.click('#tpl-back');
  await page.click('.tpl-card:has-text("Formal letter")');
  await page.fill('#tpl-f-date', '27 December 2026');
  await page.fill('#tpl-f-recipient_name', 'Ms Farhana Rahman');
  await page.fill('#tpl-f-recipient_address', 'House 12, Road 5\nDhaka 1212');
  await page.fill('#tpl-f-subject', 'Renewal');
  await page.fill('#tpl-f-sender_name', 'Abul Hasan');
  await page.click('#tpl-make');
  await expect(page.locator('#modal-template')).toBeHidden();
  const doc = await coreDocument(app);
  const kinds = doc.sections[0].blocks[2].content.inlines.slice(-3).map((i) => i.text || i.type);
  expect(kinds).toEqual(['House 12, Road 5', 'line_break', 'Dhaka 1212']);
});

test('a flyer comes with its frames, its picture and linked columns', async ({ page, app }) => {
  await page.click('#btn-from-template');
  await page.click('.tpl-card:has-text("Flyer for a product or service")');
  await page.fill('#tpl-f-headline', 'Open an account in ten minutes');
  await page.fill('#tpl-f-offer', 'Bring your ID card.');
  await page.fill('#tpl-f-organisation', 'Your Company Ltd');
  await page.fill('#tpl-f-contact', 'Visit any branch');
  await page.click('#tpl-make');
  await expect(page.locator('#modal-template')).toBeHidden();
  const doc = await coreDocument(app);
  expect(doc.title).toBe('Open an account in ten minutes');
  const { frames } = doc.sections[0].canvas.pages[0];
  expect(frames.find((f) => f.id === 'how-more-frame').content).toEqual({ type: 'linked', from: 'how-frame' });
  expect(doc.sections[0].blocks.some((b) => b.content.type === 'image')).toBe(true);
});

test('a template with mistakes lists every one and makes nothing', async ({ page, app }) => {
  const bad = path.join(app.scratch, 'bad.json');
  writeFileSync(
    bad,
    JSON.stringify({
      format: 'docugrid-template',
      version: 1,
      name: 'Bad',
      document: {
        sections: [
          {
            master_page: 'letters',
            blocks: [{ content: { type: 'paragraf', inlines: [] } }, { content: { type: 'paragraph', inlines: [{ type: 'text', text: 'Dear {{name}}' }] } }],
          },
        ],
      },
    }),
  );
  await app.pick('open', bad);
  await page.click('#btn-from-template');
  await page.click('#tpl-browse');
  await expect(page.locator('#tpl-title')).toHaveText('bad.json: fix these first');
  await expect(page.locator('#tpl-problems li')).toHaveCount(1);
  await expect(page.locator('#tpl-problems')).toContainText('uses a value DocuGrid doesn\'t know: "paragraf"');
  await expect(page.locator('#tpl-make')).toBeHidden();
  await page.click('#tpl-cancel');
  await expect(page.locator('#modal-template')).toBeHidden();
});
