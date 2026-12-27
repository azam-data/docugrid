// Phase 12: the Report look window, and Word's keys to align text and
// headings on the pages.
import { test, expect, coreDocument, fillReport } from './fixtures.mjs';

const paragraph = (id, text) => ({ id, content: { type: 'paragraph', inlines: [{ type: 'text', text }] } });
const heading = (id, text) => ({ id, content: { type: 'heading', level: 1, inlines: [{ type: 'text', text }] } });
const aligns = async (app) => (await coreDocument(app)).sections[0].blocks.map((b) => b.content.align ?? 'start');

test.use({ startEditor: 'pages' });

test('Ctrl+E centres the selected paragraphs and headings', async ({ page, app }) => {
  await fillReport(app, page, [heading('h1', 'One'), paragraph('p1', 'Two')]);
  await expect(page.locator('.live-page-img').first()).toHaveAttribute('src', /blob:/);
  await page.locator('#page-input').focus();
  await page.keyboard.press('Control+a');
  await page.keyboard.press('Control+e');
  await expect.poll(async () => new Set(await aligns(app))).toEqual(new Set(['center']));
  await page.click('#ribbon [data-align="end"]');
  await expect.poll(async () => new Set(await aligns(app))).toEqual(new Set(['end']));
});

test('a ready-made look and heading numbers are set for the whole report', async ({ page, app }) => {
  await page.click('#ribbon [role="tab"]:has-text("Layout")');
  await page.click('#ribbon .rb[data-label="Report look"]');
  await expect(page.locator('#rl-h4')).toBeHidden();
  await page.click('.look-ready button:has-text("Large print")');
  await expect(page.locator('#rl-body')).toHaveValue('14');
  await page.uncheck('#rl-numbers');
  await page.click('#modal-calc-card button:has-text("Apply")');
  await expect.poll(async () => (await app.ipc({ cmd: 'document' })).state.type_look).toMatchObject({ body_size_pt: 14, number_headings: false, text_color: '#000000' });
});
