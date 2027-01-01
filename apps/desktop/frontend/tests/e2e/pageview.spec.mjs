// Page view part 1: each section is a page sheet at its Master Page's
// paper size and margins, with the running header and footer drawn on it,
// and a section with page columns can have a line between the columns.
import { test, expect, coreDocument } from './fixtures.mjs';

const sheet = '#editor .doc-section.sheet';

test('a section is drawn as an A4 sheet with its header and footer', async ({ page, app }) => {
  await expect(page.locator(sheet)).toHaveCount(1);

  // A4 portrait at real size: 210 mm is about 794 px wide.
  const box = await page.locator(sheet).boundingBox();
  expect(box.width).toBeGreaterThan(780);
  expect(box.width).toBeLessThan(805);
  expect(box.height).toBeGreaterThan(1100);

  // The body Master Page: document title in the header, page number in the footer.
  await page.fill('#paper-title', 'Quarterly Review');
  await page.locator('#paper-title').press('Tab');
  await expect.poll(async () => (await coreDocument(app)).title).toBe('Quarterly Review');
  await expect(page.locator(`${sheet} .sheet-header`)).toContainText('Quarterly Review');
  await expect(page.locator(`${sheet} .sheet-footer .sheet-field`)).toHaveText('1');

  // The header and footer are drawn, not typed into.
  await expect(page.locator(`${sheet} .sheet-header`)).toHaveAttribute('contenteditable', 'false');
  await page.click(`${sheet} .doc-block`);
  await page.keyboard.type('Deposits grew.');
  await expect.poll(async () => (await coreDocument(app)).sections[0].blocks.length).toBe(1);
  await expect(page.locator(`${sheet} .sheet-header`)).not.toContainText('Deposits');
});

test('a line between page columns is saved in the file and drawn in the editor', async ({ page, app }) => {
  await page.click(`${sheet} .doc-block`);
  await page.keyboard.type('Deposits grew.');
  await page.click('#rtab-document-layout');
  await page.locator('#rpane-document-layout .rb[data-label="Columns"]').click();
  await expect(page.locator('#popover-columns')).toBeVisible();
  await page.fill('#columns-gap', '10');
  await page.locator('#popover-columns [data-columns="2"]').click();
  await expect.poll(async () => (await coreDocument(app)).sections[0].columns).toEqual({ count: 2, gap_mm: 10 });
  await expect(page.locator(sheet)).not.toHaveAttribute('data-col-line', /./);

  // Tick the line: the file keeps it, and the sheet's columns get a rule.
  await page.locator('#rpane-document-layout .rb[data-label="Columns"]').click();
  await expect(page.locator('#popover-columns')).toBeVisible();
  await page.check('#columns-line');
  await expect
    .poll(async () => (await coreDocument(app)).sections[0].columns)
    .toEqual({ count: 2, gap_mm: 10, line: true });
  await expect(page.locator(sheet)).toHaveAttribute('data-col-line', '1');
  const rule = await page
    .locator(`${sheet} > .sheet-body`)
    .evaluate((el) => getComputedStyle(el).columnRuleStyle);
  expect(rule).toBe('solid');

  // Undo takes the line off again.
  await page.click('#btn-undo');
  await expect.poll(async () => (await coreDocument(app)).sections[0].columns).toEqual({ count: 2, gap_mm: 10 });
  await expect(page.locator(sheet)).not.toHaveAttribute('data-col-line', /./);
});

// Page view part 2: the editor breaks the pages where the PDF does, and the
// footers show the PDF's real page numbers.
test('a long section shows the PDF page break with real page numbers', async ({ page, app }) => {
  await page.click(`${sheet} .doc-block`);
  const count = 40;
  for (let n = 1; n <= count; n++) {
    await page.keyboard.insertText(
      `Paragraph ${n}. Deposits grew while loans held steady through the quarter, and the bank kept its liquidity well above the floor set by the regulator.`,
    );
    if (n < count) await page.keyboard.press('Enter');
  }
  await expect.poll(async () => (await coreDocument(app)).sections[0].blocks.length).toBe(count);

  // One page gap before the first block of page 2 (more if the text runs on).
  const gap = page.locator(`${sheet} .page-gap`).first();
  await expect(gap).toBeVisible({ timeout: 30000 });
  await expect(gap).toHaveAttribute('data-page', '2');
  await expect(gap.locator('.page-gap-foot .sheet-field')).toHaveText('1');
  const pages = await page.locator(`${sheet} .page-gap`).count();
  await expect(page.locator(`${sheet} > .sheet-footer .sheet-field`)).toHaveText(String(pages + 1));

  // The gap is drawn, not part of the document, and the page is a page tall.
  await expect(gap).toHaveAttribute('contenteditable', 'false');
  expect((await coreDocument(app)).sections[0].blocks.length).toBe(count);
  const sheetBox = await page.locator(sheet).boundingBox();
  const gapBox = await gap.boundingBox();
  // 297 mm page: the first page ends about 1123 px below the sheet's top.
  expect(gapBox.y + gapBox.height - sheetBox.y).toBeGreaterThan(1100);
});

// Page view part 3: the Document font box lists the bundled fonts (and the
// PC's, in the app); the choice reaches the file and the editor's type.
test('the document font is set from the Layout ribbon, and undone', async ({ page, app }) => {
  await page.click('#rtab-document-layout');
  const box = page.locator('#doc-font');
  await expect(box).toBeVisible();
  await expect(box.locator('optgroup[label="Bundled with DocuGrid"] option')).toHaveCount(3);
  await box.selectOption('Noto Naskh Arabic');
  await expect
    .poll(async () => (await app.ipc({ cmd: 'document' })).state.type_look.font)
    .toBe('Noto Naskh Arabic');
  await expect
    .poll(() => page.locator('#editor').evaluate((el) => el.style.getPropertyValue('--dg-font')))
    .toContain('"Noto Naskh Arabic", "Noto Sans"');
  await expect(page.locator('#doc-file-name')).toContainText('●');

  // Undo brings the default back.
  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await app.ipc({ cmd: 'document' })).state.type_look.font).toBe(null);
});

// Phase 17: the choice to keep whole fonts reaches the file, and is undone.
test('whole fonts are switched on from the Layout ribbon', async ({ page, app }) => {
  await page.click('#rtab-document-layout');
  await page.getByRole('button', { name: 'Fonts in the file' }).click();
  await expect(page.locator('#modal-calc')).toContainText('only the fonts that come with DocuGrid');
  await page.check('#ff-whole');
  await page.locator('#modal-calc').getByRole('button', { name: 'Apply' }).click();
  await expect.poll(async () => (await app.ipc({ cmd: 'fonts' })).keep_whole).toBe(true);
  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await app.ipc({ cmd: 'fonts' })).keep_whole).toBe(false);
});

// Phase 17: the choice to keep full pictures reaches the file, and is undone.
test('full pictures are switched on from the Layout ribbon', async ({ page, app }) => {
  const kept = async () => (await app.ipc({ cmd: 'state' })).keep_full_pictures;
  await page.click('#rtab-document-layout');
  await page.getByRole('button', { name: 'Pictures in the file' }).click();
  await page.check('#pf-full');
  await page.locator('#modal-calc').getByRole('button', { name: 'Apply' }).click();
  await expect.poll(kept).toBe(true);
  await page.keyboard.press('Control+z');
  await expect.poll(kept).toBe(false);
});
