// Phase 11 part 3: find and replace on the pages and in the classic editor,
// and the word, character and page counts in the status bar.
import { test, expect, coreDocument, blockTexts, fillReport } from './fixtures.mjs';

/** Two paragraphs and a caption about deposits; "deposits" also runs into
 * bold text, in Bangla and in a footnote. */
async function fill(app, page) {
  // A caption needs a table that is there, or the pages can't be laid out.
  await app.ipc({ cmd: 'calc_set_cells', sheet: 'Sheet1', top: 1, left: 1, rows: [['Month', 'Amount'], ['Jan', '10']] });
  const range = { top: 1, left: 1, bottom: 2, right: 2 };
  expect((await app.ipc({ cmd: 'calc_create_table', sheet: 'Sheet1', name: 'Months', header: true, range })).kind).toBe('calc_changed');
  const text = (t, marks) => ({ type: 'text', text: t, ...(marks ? { marks } : {}) });
  const paragraph = (id, inlines) => ({ id, content: { type: 'paragraph', inlines } });
  const blocks = [
    paragraph('f1', [text('Deposits grew and dep'), text('osits', { bold: true }), text(' stayed.'), { type: 'footnote', inlines: [text('Term deposits.')] }]),
    paragraph('f2', [text('ব্যাংকের আমানত বেড়েছে')]),
    { id: 'f3', content: { type: 'table', table: 'Months', caption: [text('Deposits by month')] } },
  ];
  await fillReport(app, page, blocks);
}

const count = (page) => page.locator('#find-count');

for (const editor of ['classic', 'pages']) {
  test.describe(editor, () => {
    test.use({ startEditor: editor });

    test(`find, next, replace and replace all (${editor})`, async ({ page, app }) => {
      await fill(app, page);
      const marks = page.locator(editor === 'pages' ? '#live-pages .live-mark' : '#editor .found');
      const now = page.locator(editor === 'pages' ? '#live-pages .live-mark.found-now' : '#editor .found-now');
      if (editor === 'pages') await expect(page.locator('.live-page-img').first()).toBeVisible();

      await page.keyboard.press('Control+f');
      await expect(page.locator('#find-text')).toBeFocused();
      await page.fill('#find-text', 'deposits');
      await expect(count(page)).toHaveText('1 of 4');
      await expect(now.first()).toBeVisible();
      expect(await marks.count()).toBeGreaterThanOrEqual(4);
      await page.keyboard.press('Enter');
      await expect(count(page)).toHaveText('2 of 4');
      await page.keyboard.press('Shift+Enter');
      await page.keyboard.press('Shift+Enter');
      await expect(count(page)).toHaveText('4 of 4');
      await page.check('#find-case');
      await expect(count(page)).toContainText('of 2');
      await page.uncheck('#find-case');
      await page.fill('#find-text', 'ব্যাংক');
      await expect(count(page)).toHaveText('1 of 1');
      await page.check('#find-words');
      await expect(count(page)).toHaveText('No matches');
      await page.uncheck('#find-words');

      await page.fill('#find-text', 'deposits');
      await expect(count(page)).toContainText('of 4');
      await page.keyboard.press('Control+h');
      await page.fill('#find-with', 'savings');
      await page.click('#find-all');
      await expect(count(page)).toHaveText('No matches');
      await expect.poll(async () => blockTexts(await coreDocument(app))[0]).toBe('savings grew and savings stayed.');
      await page.click('#btn-undo');
      await expect.poll(async () => blockTexts(await coreDocument(app))[0]).toBe('Deposits grew and deposits stayed.');

      await expect(count(page)).toContainText('of 4');
      await page.click('#find-one');
      await expect(count(page)).toContainText('of 3');
      await page.locator('#find-text').press('Escape');
      await expect(page.locator('#find-bar')).toBeHidden();
      await expect(marks).toHaveCount(0);
    });

    test(`the status bar counts the report and the selection (${editor})`, async ({ page, app }) => {
      await fill(app, page);
      // 5 words, 2 in the footnote, 3 in Bangla, 3 in the caption.
      await expect(page.locator('#status-words')).toHaveText('13 words');
      await expect(page.locator('#status-pages')).toHaveText('1 page');
      await page.keyboard.press('Control+f');
      await page.fill('#find-text', 'grew and');
      await expect(page.locator('#status-words')).toHaveText('2 of 13 words');
      await expect(page.locator('#status-characters')).toHaveText(/^8 of \d+ characters$/);
    });
  });
}
