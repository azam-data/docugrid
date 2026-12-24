// Phase 11 part 7: sparklines, small charts in a line of text.
import { test, expect, coreDocument } from './fixtures.mjs';

const sparklines = async (app) => {
  const blocks = (await coreDocument(app)).sections.flatMap((s) => s.blocks);
  return blocks.flatMap((b) => b.content.inlines || []).filter((i) => i.type === 'sparkline');
};

async function calcTable(app) {
  const rows = [['Month', 'Amount'], ['Jan', '10'], ['Feb', '30'], ['Mar', '20']];
  await app.ipc({ cmd: 'calc_set_cells', sheet: 'Sheet1', top: 1, left: 1, rows });
  const made = await app.ipc({ cmd: 'calc_create_table', sheet: 'Sheet1', name: 'Sales', header: true, range: { top: 1, left: 1, bottom: 4, right: 2 } });
  expect(made.kind).toBe('calc_changed');
}

test('a sparkline is added, changed and undone in the classic editor', async ({ page, app }) => {
  await calcTable(app);
  await page.locator('#editor .ProseMirror').click();
  await page.keyboard.type('Sales ');
  await page.click('#ribbon [role="tab"]:has-text("Insert")');
  await page.click('#ribbon .rb[data-label="Sparkline"]');
  await page.click('#modal-calc .picker-item:has-text("Month")');
  await expect(page.locator('#spark-preview')).toContainText('at least two numbers');
  await page.click('#modal-calc .picker-item:has-text("Amount")');
  await expect(page.locator('#spark-preview img')).toBeVisible();
  await page.click('#modal-calc .btn-primary');
  await expect.poll(() => sparklines(app)).toEqual([{ type: 'sparkline', reference: 'Sales[Amount]' }]);
  // As high as a capital letter, so the line is no taller.
  const picture = page.locator('#editor .inline-sparkline img');
  await expect(picture).toBeVisible();
  expect((await picture.boundingBox()).height).toBeLessThan(16);

  await page.click('#editor .inline-sparkline');
  await page.selectOption('#cd-style', 'bars');
  await page.click('#modal-calc .btn-primary');
  await expect.poll(async () => (await sparklines(app))[0].style).toBe('bars');
  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await sparklines(app))[0].style).toBe(undefined);
});
