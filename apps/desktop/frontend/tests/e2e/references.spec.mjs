// Phase 11 part 8: citations, the reference list and the index.
import { test, expect, coreDocument } from './fixtures.mjs';

const blocks = async (app) => (await coreDocument(app)).sections.flatMap((s) => s.blocks);
const inlines = async (app) => (await blocks(app)).flatMap((b) => b.content.inlines || []);

async function insert(page, label) {
  await page.click('#ribbon [role="tab"]:has-text("References")');
  await page.click(`#ribbon .rb[data-label="${label}"]`);
}

test('a source is added, cited and listed', async ({ page, app }) => {
  await page.locator('#editor .ProseMirror').click();
  await page.keyboard.type('As reported ');
  await insert(page, 'Citation');
  await page.fill('#cd-authors', 'Bangladesh Bank');
  await page.fill('#cd-title', 'Annual Report');
  await page.fill('#cd-year', '2023');
  await page.click('#modal-calc .btn-primary');
  await page.fill('#cd-pages', '12');
  await page.click('#modal-calc .btn-primary');
  await expect(page.locator('#editor .citation')).toHaveText('(Bangladesh Bank, 2023, p. 12)');
  expect((await inlines(app)).find((i) => i.type === 'citation')).toEqual({ type: 'citation', source: 'bangladeshbank2023', pages: '12' });

  await insert(page, 'Reference list');
  await expect(page.locator('#editor .ref-entry')).toHaveText('Bangladesh Bank (2023). Annual Report.');
});

test('words are marked for the index everywhere, listed, and taken out', async ({ page, app }) => {
  await page.locator('#editor .ProseMirror').click();
  await page.keyboard.type('Liquidity is strong. The liquidity ratio rose');
  // Typed and counted: an answer to the typing that comes in the same
  // moment as the keys below could put the cursor back.
  await expect(page.locator('#status-words')).toHaveText('7 words');
  await page.keyboard.press('Home');
  await page.keyboard.press('Control+Shift+ArrowRight');
  await expect(page.locator('#status-words')).toHaveText('1 of 7 words');
  await insert(page, 'Mark for index');
  await expect(page.locator('#cd-term')).toHaveValue('Liquidity');
  await page.check('#cd-all');
  await page.click('#modal-calc .btn-primary');
  const marked = async () => (await inlines(app)).filter((i) => i.marks?.index).map((i) => i.text.trim());
  await expect.poll(marked).toEqual(['Liquidity', 'liquidity']);
  await expect(page.locator('#editor .index-mark')).toHaveCount(2);

  await insert(page, 'Index');
  await expect(page.locator('#editor .index-line')).toHaveText('Liquidity (2 places)');

  await page.locator('#editor .index-mark').first().click();
  await insert(page, 'Mark for index');
  await page.fill('#cd-sub', 'position');
  await page.click('#modal-calc .btn-primary');
  await expect(page.locator('#editor .index-line.sub')).toHaveText('position (1 place)');

  await page.locator('#editor .index-mark').first().click();
  await insert(page, 'Mark for index');
  await page.check('#cd-out');
  await page.click('#modal-calc .btn-primary');
  await expect.poll(marked).toEqual(['liquidity']);
  await page.keyboard.press('Control+z');
  await expect.poll(marked).toEqual(['Liquidity', 'liquidity']);
});
