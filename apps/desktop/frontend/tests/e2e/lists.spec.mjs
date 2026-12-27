// Phase 12: list formats and list levels, from the menu and the keyboard, on
// the pages.
import { test, expect, coreDocument, fillReport } from './fixtures.mjs';

const paragraph = (id, text) => ({ id, content: { type: 'paragraph', inlines: [{ type: 'text', text }] } });
const list = async (app) => (await coreDocument(app)).sections[0].blocks.find((b) => b.content.type === 'list')?.content;
const said = (items = []) => items.map((i) => i.inlines.map((t) => t.text).join('') + (i.children ? `(${said(i.children)})` : '')).join(' ');

test.use({ startEditor: 'pages' });

test('a paragraph becomes a numbered list with levels', async ({ page, app }) => {
  await fillReport(app, page, [paragraph('p1', 'One')]);
  await expect(page.locator('.live-page-img').first()).toHaveAttribute('src', /blob:/);
  const pick = async (item) => {
    await page.click('#fmt-list');
    await page.locator('#pop-menu').getByText(item).click();
  };
  await page.locator('#page-input').focus();
  await page.keyboard.press('Control+Home');
  await pick('1  1.1  1.1.1');
  await expect.poll(async () => (await list(app))?.look).toEqual({ markers: ['1.1'] });
  await page.keyboard.press('End');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Tab');
  await page.keyboard.type('Two');
  await expect.poll(async () => said((await list(app)).items)).toMatch(/\(Two\)$/);
  await page.keyboard.press('Home');
  await page.keyboard.press('Shift+Tab');
  await expect.poll(async () => said((await list(app)).items)).toMatch(/ Two$/);
  await pick('Start at');
  await page.fill('#cd-start', '4');
  await page.locator('#modal-calc-card').getByRole('button', { name: 'Apply' }).click();
  await expect.poll(async () => (await list(app)).look).toEqual({ markers: ['1.1'], start: 4 });
});
