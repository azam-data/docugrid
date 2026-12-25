// Phase WP: line spacing, space and indents from the Home tab.
import { test, expect, coreDocument, fillReport } from './fixtures.mjs';

const paragraph = (id, text) => ({ id, content: { type: 'paragraph', inlines: [{ type: 'text', text }] } });
const formats = async (app) => (await coreDocument(app)).sections[0].blocks.map((b) => b.format ?? null);

test.use({ startEditor: 'pages' });

async function selectAll(page) {
  await page.locator('#page-input').focus();
  await page.keyboard.press('Control+a');
}

// Three paragraphs: the two put in, and the empty one of a new report.
test('the menu, the buttons and the window space what is selected', async ({ page, app }) => {
  await fillReport(app, page, [paragraph('p1', 'One'), paragraph('p2', 'Two')]);
  await expect(page.locator('.live-page-img').first()).toHaveAttribute('src', /blob:/);
  await selectAll(page);
  await page.click('#fmt-spacing');
  await page.click('#pop-menu .menu-item:has-text("1.5 lines")');
  await expect.poll(() => formats(app)).toEqual(Array(3).fill({ line_percent: 150 }));

  await selectAll(page);
  await page.click('#fmt-indent-more');
  await expect.poll(() => formats(app)).toEqual(Array(3).fill({ line_percent: 150, indent_start_tenths_mm: 100 }));
  await page.keyboard.press('Control+z');
  await expect.poll(() => formats(app)).toEqual(Array(3).fill({ line_percent: 150 }));

  await selectAll(page);
  await page.click('#fmt-spacing');
  await page.click('#pop-menu .menu-item:has-text("Paragraph window")');
  await expect(page.locator('#modal-calc-title')).toHaveText('Paragraph');
  await page.fill('#pf-line', '9');
  await page.click('#modal-calc .btn-primary');
  await expect(page.locator('#modal-calc')).toBeVisible();
  await page.fill('#pf-line', '1.5');
  await page.fill('#pf-after', '0');
  await page.selectOption('#pf-special', 'hanging');
  await page.fill('#pf-by', '12.7');
  await page.click('#modal-calc .btn-primary');
  await expect.poll(() => formats(app)).toEqual(Array(3).fill({ space_after_pt: 0, line_percent: 150, first_line_tenths_mm: -127 }));
});
