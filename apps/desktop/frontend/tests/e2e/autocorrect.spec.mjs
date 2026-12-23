// Phase 11 part 5: AutoCorrect while typing, on the pages and in the
// classic editor: quotes, dashes, the user's own replacements, undo.
import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

const firstText = async (app) => blockTexts(await coreDocument(app))[0];

for (const editor of ['classic', 'pages']) {
  test.describe(editor, () => {
    test.use({ startEditor: editor });

    test(`typing is corrected and one undo takes it back (${editor})`, async ({ page, app }) => {
      const bank = { typed: 'bb', put: 'Bangladesh Bank' };
      await page.click(editor === 'pages' ? '.live-blank' : '#editor .ProseMirror p');
      await page.keyboard.type('"rate" isn\'t a - b--c');
      await expect.poll(() => firstText(app)).toBe('“rate” isn’t a – b—c');
      await page.keyboard.press('Control+z');
      await expect.poll(() => firstText(app)).toBe('“rate” isn’t a – b--c');
      await page.keyboard.type('d');
      await expect.poll(() => firstText(app)).toBe('“rate” isn’t a – b--cd');

      // The user's own, set in the dialog.
      await page.click('#rtab-document-review');
      await page.locator('#ribbon .rb[data-label="AutoCorrect"]').click();
      await page.fill('#cd-replacements', `${bank.typed} = ${bank.put}`);
      await page.locator('#modal-calc-card').getByRole('button', { name: 'Save' }).click();
      await expect.poll(async () => (await app.ipc({ cmd: 'writing_settings' })).replacements).toEqual([bank]);
      await page.locator(editor === 'pages' ? '#page-input' : '#editor .ProseMirror').focus();
      await page.keyboard.type(' bb');
      await page.keyboard.press('Enter');
      await expect.poll(() => firstText(app)).toBe('“rate” isn’t a – b--cd Bangladesh Bank');
    });
  });
}
