// Phase WP session 8: footnotes, endnotes, cross-references and contents
// lists from the References tab.
import { test, expect, coreDocument } from './fixtures.mjs';

const blocks = async (app) => (await coreDocument(app)).sections.flatMap((s) => s.blocks);
const inlines = async (app) => (await blocks(app)).flatMap((b) => b.content.inlines || []);

async function insert(page, label) {
  await page.click('#ribbon [role="tab"]:has-text("References")');
  await page.click(`#ribbon .rb[data-label="${label}"]`);
}

test('an endnote is put in, changed and printed by section', async ({ page, app }) => {
  await page.locator('#editor .ProseMirror').click();
  await page.keyboard.type('As agreed');
  await insert(page, 'Endnote');
  await page.fill('#cd-text', 'Minutes of May');
  await page.selectOption('#cd-at', 'section');
  await page.click('#modal-calc .btn-primary');
  await expect(page.locator('#editor .footnote-mark')).toHaveText('‡');
  await expect.poll(async () => (await coreDocument(app)).endnotes_at).toBe('section');

  await page.locator('#editor .footnote-mark').click();
  await page.selectOption('#cd-place', 'foot');
  await page.click('#modal-calc .btn-primary');
  await expect.poll(async () => (await inlines(app)).find((i) => i.type === 'footnote')).toEqual({ type: 'footnote', inlines: [{ type: 'text', text: 'Minutes of May' }] });
});

test('a cross-reference follows its heading, and a contents list goes in', async ({ page, app }) => {
  await page.locator('#editor .ProseMirror').click();
  await page.selectOption('#fmt-style', 'h1');
  await page.keyboard.type('Capital');
  await page.keyboard.press('Enter');
  await page.keyboard.type('See ');
  await insert(page, 'Cross-reference');
  await page.click('#modal-calc .btn-primary');
  // Headings are numbered, so the reference says the number, as the PDF does.
  await expect(page.locator('#editor .cross-ref')).toHaveText('Section 1');

  await insert(page, 'Contents list');
  await page.selectOption('#cd-levels', '2');
  await page.click('#modal-calc .btn-primary');
  await expect.poll(async () => (await blocks(app)).map((b) => b.content).find((c) => c.type === 'contents')).toEqual({ type: 'contents', list: 'headings', levels: 2 });
});
