// Page columns (Phase 4b part 5b): a section gets 1 to 4 columns from the
// Layout tab, blocks span or flow, and a column break starts the next column.
import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

const firstLine = '#editor .doc-section .doc-block';

async function layoutTab(page) {
  await page.click('#rtab-document-layout');
  return page.locator('#rpane-document-layout');
}

test('a section gets page columns, blocks span or flow, and a column break moves text', async ({ page, app }) => {
  await page.click(firstLine);
  for (const line of ['# Overview', 'Deposits grew.', 'Loans held steady.']) {
    await page.keyboard.type(line);
    if (line !== 'Loans held steady.') await page.keyboard.press('Enter');
  }
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Overview', 'Deposits grew.', 'Loans held steady.']);

  // Two columns with a 10 mm gap.
  const pane = await layoutTab(page);
  await page.locator('#editor .doc-block', { hasText: 'Deposits grew.' }).click();
  await pane.locator('.rb[data-label="Columns"]').click();
  await expect(page.locator('#popover-columns')).toBeVisible();
  await page.fill('#columns-gap', '10');
  await page.locator('#popover-columns [data-columns="2"]').click();
  await expect.poll(async () => (await coreDocument(app)).sections[0].columns).toEqual({ count: 2, gap_mm: 10 });
  await expect(page.locator('#editor .doc-section')).toHaveAttribute('data-columns', '2');

  // Heading 1 spans by default; paragraphs flow.
  const heading = page.locator('#editor .doc-block', { hasText: 'Overview' });
  const deposits = page.locator('#editor .doc-block', { hasText: 'Deposits grew.' });
  const loans = page.locator('#editor .doc-block', { hasText: 'Loans held steady.' });
  await expect(heading).toHaveAttribute('data-col', 'span');
  await expect(deposits).toHaveAttribute('data-col', 'flow');

  // Span columns on the heading: it flows now, and the file says so.
  await heading.click();
  await pane.locator('.rb[data-label="Span columns"]').click();
  await expect(heading).toHaveAttribute('data-col', 'flow');
  await expect.poll(async () => (await coreDocument(app)).sections[0].blocks[0].span).toBe(false);
  await pane.locator('.rb[data-label="Span columns"]').click();
  await expect(heading).toHaveAttribute('data-col', 'span');
  await expect.poll(async () => (await coreDocument(app)).sections[0].blocks[0].span).toBeUndefined();

  // A column break after the first paragraph puts the second in column 2.
  await deposits.click();
  await page.keyboard.press('End');
  await pane.locator('.rb[data-label="Column break"]').click();
  await expect.poll(async () => (await coreDocument(app)).sections[0].blocks.map((b) => b.content.type)).toContain('column_break');
  await expect(page.locator('#editor .column-break')).toHaveCount(1);
  await expect
    .poll(async () => {
      const a = await deposits.boundingBox();
      const b = await loans.boundingBox();
      return b.x - a.x;
    })
    .toBeGreaterThan(40);
  await expect(page.locator('#section-list .ol-block', { hasText: 'Column break' })).toHaveCount(1);

  // One column again: no columns in the file, every block full width.
  await pane.locator('.rb[data-label="Columns"]').click();
  await page.locator('#popover-columns [data-columns="1"]').click();
  await expect.poll(async () => (await coreDocument(app)).sections[0].columns).toBeUndefined();
  await expect(page.locator('#editor .doc-section')).not.toHaveAttribute('data-columns', /./);
  await expect(page.locator('#editor [data-col]')).toHaveCount(0);

  // Undo brings the two columns back.
  await page.click('#btn-undo');
  await expect.poll(async () => (await coreDocument(app)).sections[0].columns).toEqual({ count: 2, gap_mm: 10 });
});

test('the app core refuses columns out of range', async ({ app }) => {
  const doc = await coreDocument(app);
  const section = doc.sections[0].id;
  for (const columns of [{ count: 5, gap_mm: 6 }, { count: 1, gap_mm: 6 }, { count: 2, gap_mm: 30 }]) {
    const r = await app.ipc({ cmd: 'edit', label: 'Columns', commands: [{ op: 'set_section_columns', section, columns }] });
    expect(r.kind, JSON.stringify(columns)).toBe('error');
  }
  expect((await coreDocument(app)).sections[0].columns).toBeUndefined();
});
