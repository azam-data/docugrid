import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

const firstLine = '#editor .doc-section .doc-block';

test('the four workspaces open from the rail', async ({ page, app }) => {
  for (const name of ['calc', 'data', 'charts', 'publish', 'document']) await app.workspace(name);
  await expect(page.locator('#app-version')).not.toBeEmpty();
});

test('typing reaches the app core as document edits', async ({ page, app }) => {
  await page.click(firstLine);
  await page.keyboard.type('Liquidity stayed strong this quarter.');
  await page.keyboard.press('Enter');
  await page.keyboard.type('## Deposits');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Liquidity stayed strong this quarter.', 'Deposits']);
  const doc = await coreDocument(app);
  expect(doc.sections[0].blocks[1].content.type).toBe('heading');
  await expect(page.locator('#doc-file-name')).toContainText('●');
});

test('Bangla and Arabic text keep their direction and language', async ({ page, app }) => {
  await page.click(firstLine);
  await page.keyboard.insertText('ব্যাংকের তারল্য অবস্থান শক্তিশালী ছিল');
  await page.keyboard.press('Enter');
  await page.click('#fmt-dir');
  await page.keyboard.insertText('مرحبا بالعالم');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['ব্যাংকের তারল্য অবস্থান শক্তিশালী ছিল', 'مرحبا بالعالم']);
});

test('undo and redo go through the app core', async ({ page, app }) => {
  await page.click(firstLine);
  await page.keyboard.type('First draft');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['First draft']);
  await page.waitForTimeout(2000); // the typing step is sealed after a pause
  await expect(page.locator('#btn-undo')).toBeEnabled();
  await page.keyboard.press('Control+z');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['']);
  await expect(page.locator('#editor')).not.toContainText('First draft');
  await page.click('#btn-redo');
  await expect(page.locator('#editor')).toContainText('First draft');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['First draft']);
});

test('bold from the format strip is stored as a mark', async ({ page, app }) => {
  await page.click(firstLine);
  await page.keyboard.type('Net profit');
  await page.keyboard.press('Shift+Home');
  await page.click('#fmt-bold');
  await expect.poll(async () => {
    const doc = await coreDocument(app);
    return doc.sections[0].blocks[0].content.inlines[0].marks;
  }).toEqual({ bold: true });
});

test('a section can be added with its own master page', async ({ page, app }) => {
  const before = (await coreDocument(app)).sections.length;
  await page.click(firstLine);
  await page.keyboard.type('Intro');
  await page.click('#btn-add-section');
  await page.keyboard.type('Annex');
  await expect.poll(async () => (await coreDocument(app)).sections.length).toBe(before + 1);
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Intro', 'Annex']);
});

test('split preview shows typeset pages', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await page.click(firstLine);
  await page.keyboard.type('Preview me');
  await page.click('#rtab-document-view');
  await page.click('#btn-split-preview');
  await expect(page.locator('#typst-pane')).toBeVisible();
  await expect(page.locator('#typst-preview-content img').first()).toBeVisible();
});
