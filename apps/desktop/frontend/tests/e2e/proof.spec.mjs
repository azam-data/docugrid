// Phase 11 part 5: the spelling and grammar checks on the pages and in the
// classic editor: underlines, F7, the right-click menu, fixes and the
// user's own words.
import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

const text = (t, marks) => ({ type: 'text', text: t, ...(marks ? { marks } : {}) });
const paragraph = (id, inlines) => ({ id, content: { type: 'paragraph', inlines } });
const MISSPELLED = [
  paragraph('p1', [text('The liqudity rep'), text('rot', { bold: true }), text(' is fine.'), { type: 'footnote', inlines: [text('A sorce.')] }]),
  paragraph('p2', [text('বাংলাাা ভাষা')]),
];

async function fill(app, page, blocks = MISSPELLED) {
  const doc = await coreDocument(app);
  const section = doc.sections[0].id;
  const commands = blocks.map((block, index) => ({ op: 'insert_block', section, index, block }));
  expect((await app.ipc({ cmd: 'edit', label: 'Fill', commands })).kind).toBe('edited');
  // The window reads the core's document again.
  await page.evaluate(() => {
    document.getElementById('btn-redo').disabled = false;
  });
  await page.click('#btn-redo');
}

const firstText = async (app) => blockTexts(await coreDocument(app))[0];

for (const editor of ['classic', 'pages']) {
  test.describe(editor, () => {
    test.use({ startEditor: editor });

    test(`misspelled words are underlined and fixed (${editor})`, async ({ page, app }) => {
      await fill(app, page);
      const under = page.locator(editor === 'pages' ? '#live-pages .live-proof.proof-spelling' : '#editor .proof-spelling');
      // One, one in two parts, the footnote and the Bangla one.
      await expect.poll(() => under.count()).toBeGreaterThanOrEqual(4);
      const menu = page.locator('#pop-menu');

      // F7 steps through them in reading order, the footnote's too.
      for (const word of ['liqudity', 'reprot', 'sorce', 'বাংলাাা', 'liqudity']) {
        await page.keyboard.press('F7');
        await expect(menu).toBeVisible();
        await expect(menu).toHaveAttribute('aria-label', `Spelling: ${word}`);
        await page.keyboard.press('Escape');
        await expect(menu).toBeHidden();
      }

      // A right-click on the word.
      const box = await under.first().boundingBox();
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { button: 'right' });
      await expect(menu).toHaveAttribute('aria-label', 'Spelling: liqudity');
      await menu.getByRole('menuitem', { name: 'liquidity', exact: true }).click();
      await expect.poll(() => firstText(app)).toBe('The liquidity reprot is fine.');
      await page.click('#btn-undo');
      await expect.poll(() => firstText(app)).toBe('The liqudity reprot is fine.');

      // The user's own words.
      await page.keyboard.press('F7');
      await menu.getByRole('menuitem', { name: 'Add to my dictionary' }).click();
      const words = async () => (await app.ipc({ cmd: 'writing_settings' })).words;
      await expect.poll(words).toHaveLength(1);

      await page.evaluate(() => document.getElementById('btn-spelling').click());
      await expect(under).toHaveCount(0);
    });

    test(`grammar mistakes are underlined, fixed and ignored (${editor})`, async ({ page, app }) => {
      await fill(app, page, [paragraph('p1', [text('The Board could of approved an loan for the organisation.')])]);
      const under = page.locator(editor === 'pages' ? '#live-pages .live-proof.proof-grammar' : '#editor .proof-grammar');
      await expect(under).toHaveCount(2);
      const menu = page.locator('#pop-menu');
      await page.keyboard.press('F7');
      await expect(menu).toHaveAttribute('aria-label', 'Grammar: could of');
      await expect(menu.locator('.menu-note')).toContainText('have');
      await menu.getByRole('menuitem', { name: 'could have', exact: true }).click();
      await expect.poll(() => firstText(app)).toBe('The Board could have approved an loan for the organisation.');
      await expect(under).toHaveCount(1);

      // Turned off for good, and on again.
      await page.keyboard.press('F7');
      await expect(menu).toHaveAttribute('aria-label', 'Grammar: an');
      await menu.getByRole('menuitem', { name: 'Stop checking for this' }).click();
      await expect(under).toHaveCount(0);
      const settings = () => app.ipc({ cmd: 'writing_settings' });
      const [rule] = (await settings()).rules_off;
      expect(rule).toBeTruthy();
      expect((await app.ipc({ cmd: 'set_writing_settings', rules_off: [] })).rules_off).toEqual([]);
    });
  });
}

test.describe('typing', () => {
  test.use({ startEditor: 'pages' });

  test('a word is underlined once it is typed to its end', async ({ page }) => {
    await page.locator('.live-blank').click();
    await page.keyboard.type('The repotr');
    const under = page.locator('#live-pages .live-proof');
    await expect(page.locator('.live-page-img').first()).toBeVisible();
    await page.waitForTimeout(800);
    await expect(under).toHaveCount(0);
    await page.keyboard.type(' ');
    await expect(under).toHaveCount(1);
  });
});
