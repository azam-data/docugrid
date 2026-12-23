// Phase 11 part 6: quicker editing: dragging text, change case, the format
// painter, hidden marks and saved texts.
import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

const text = (t, marks) => ({ type: 'text', text: t, ...(marks ? { marks } : {}) });
const paragraph = (id, inlines, more = {}) => ({ id, content: { type: 'paragraph', inlines, ...more } });

async function fill(app, page) {
  const section = (await coreDocument(app)).sections[0].id;
  const blocks = [paragraph('q1', [text('the quick brown fox. ok')]), paragraph('q2', [text('bold', { bold: true }), text(' look')], { align: 'center' })];
  const commands = blocks.map((block, index) => ({ op: 'insert_block', section, index, block }));
  expect((await app.ipc({ cmd: 'edit', label: 'Fill', commands })).kind).toBe('edited');
  await page.evaluate(() => {
    document.getElementById('btn-redo').disabled = false;
  });
  await page.click('#btn-redo');
}

const firstText = async (app) => blockTexts(await coreDocument(app))[0];

test.describe('pages', () => {
  test.use({ startEditor: 'pages' });

  /** Where offset `at` of block `q1` is on screen. */
  async function spot(app, page, at) {
    const { caret } = await app.ipc({ cmd: 'live_place', block: 'q1', slot: 'body', offset: at });
    const box = await page.locator('.live-page').first().boundingBox();
    const px = 96 / 72;
    return [box.x + caret.at.x * px, box.y + ((caret.at.top + caret.at.bottom) / 2) * px];
  }

  async function drag(page, from, to) {
    await page.mouse.move(...from);
    await page.mouse.down();
    await page.mouse.move(...to, { steps: 5 });
    await page.mouse.up();
  }

  test('selected text is dragged, changed in case and undone', async ({ page, app }) => {
    await fill(app, page);
    await expect(page.locator('.live-page-img').first()).toHaveAttribute('src', /blob:/);
    const shade = page.locator('.live-shade-box');
    await drag(page, await spot(app, page, 4), await spot(app, page, 9));
    await expect(shade).toHaveCount(1);
    await page.keyboard.press('Shift+F3');
    await expect.poll(() => firstText(app)).toBe('the Quick brown fox. ok');
    await expect(shade).toHaveCount(1);
    await drag(page, await spot(app, page, 6), await spot(app, page, 19));
    await expect.poll(() => firstText(app)).toBe('the brown fox Quick. ok');
    await page.keyboard.press('Control+z');
    await expect.poll(() => firstText(app)).toBe('the Quick brown fox. ok');
  });

  test('hidden marks show and go', async ({ page, app }) => {
    await fill(app, page);
    await page.keyboard.press('Control+Shift+Digit8');
    await expect(page.locator('.live-hidden text').first()).toHaveText('¶');
    await page.click('#fmt-hidden');
    await expect(page.locator('.live-hidden svg')).toHaveCount(0);
  });
});

test('the format painter gives a paragraph the look of another', async ({ page, app }) => {
  await fill(app, page);
  await page.locator('#editor [data-id="q2"] strong').click();
  await page.click('#fmt-painter');
  await page.locator('#editor [data-id="q1"]').click();
  await expect.poll(async () => (await coreDocument(app)).sections[0].blocks[0].content.align).toBe('center');
  await expect(page.locator('#fmt-painter')).toHaveAttribute('aria-pressed', 'false');
});

test('a text is saved, put in and deleted', async ({ page, app }) => {
  await fill(app, page);
  await page.locator('#editor [data-id="q1"]').click();
  await page.click('#rtab-document-insert');
  const saved = page.locator('#ribbon').getByRole('button', { name: 'Saved text' });
  const menu = page.locator('#pop-menu');
  await saved.click();
  await menu.getByRole('menuitem', { name: 'Save the selected text…' }).click();
  await page.fill('#cd-name', 'Note');
  await page.locator('#modal-calc-card').getByRole('button', { name: 'Save' }).click();
  await saved.click();
  await menu.getByRole('menuitem', { name: 'Note', exact: true }).click();
  await expect.poll(async () => blockTexts(await coreDocument(app))[1]).toBe('the quick brown fox. ok');
  await saved.click();
  await menu.getByRole('menuitem', { name: 'Rename or delete…' }).click();
  await page.fill('#cd-text-0', '');
  await page.locator('#modal-calc-card').getByRole('button', { name: 'Save' }).click();
  await expect.poll(async () => (await app.ipc({ cmd: 'saved_texts' })).texts.length).toBe(0);
});
