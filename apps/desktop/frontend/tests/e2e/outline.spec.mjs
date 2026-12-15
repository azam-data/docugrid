import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

const firstLine = '#editor .doc-section .doc-block';

async function writeReport(page, app) {
  await page.click(firstLine);
  for (const line of ['Intro', '## Deposits', 'Term deposits grew.', '## Loans', 'Loans held steady.']) {
    await page.keyboard.type(line);
    if (line !== 'Loans held steady.') await page.keyboard.press('Enter');
  }
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Intro', 'Deposits', 'Term deposits grew.', 'Loans', 'Loans held steady.']);
}

function row(page, text) {
  return page.locator('#section-list .ol-block', { hasText: text }).first();
}

async function act(page, text, name) {
  const r = row(page, text);
  await r.hover();
  await r.getByRole('button', { name, exact: true }).click();
}

test('the outline lists every block and moves a heading with its content', async ({ page, app }) => {
  await writeReport(page, app);
  await expect(page.locator('#section-list .ol-block')).toHaveCount(5);
  await expect(page.locator('#outline-count')).toHaveText('5 blocks');
  await expect(row(page, 'Deposits').locator('.ol-icon')).toHaveText('H2');

  await act(page, 'Loans', 'Move up');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Intro', 'Loans', 'Loans held steady.', 'Deposits', 'Term deposits grew.']);
  await expect(page.locator('#btn-undo')).toHaveAttribute('title', /Move heading and its content/);
  await page.click('#btn-undo');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Intro', 'Deposits', 'Term deposits grew.', 'Loans', 'Loans held steady.']);

  // Alt+Shift+Down moves the block the cursor is in.
  await page.locator('#editor .doc-block', { hasText: 'Intro' }).click();
  await page.keyboard.press('Alt+Shift+ArrowDown');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Deposits', 'Intro', 'Term deposits grew.', 'Loans', 'Loans held steady.']);
});

test('outline rows duplicate, delete and fold', async ({ page, app }) => {
  await writeReport(page, app);
  await act(page, 'Term deposits grew.', 'Duplicate');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Intro', 'Deposits', 'Term deposits grew.', 'Term deposits grew.', 'Loans', 'Loans held steady.']);
  await act(page, 'Intro', 'Delete');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Deposits', 'Term deposits grew.', 'Term deposits grew.', 'Loans', 'Loans held steady.']);

  // Folding a heading hides what is under it, in the outline only.
  await row(page, 'Deposits').getByRole('button', { name: 'Fold what is under this heading' }).click();
  await expect(page.locator('#section-list .ol-block')).toHaveCount(3);
  await page.click('#btn-outline-fold');
  await expect(page.locator('#section-list .ol-block')).toHaveCount(2);
  await page.click('#btn-outline-unfold');
  await expect(page.locator('#section-list .ol-block')).toHaveCount(5);
  await expect(page.locator('#editor')).toContainText('Loans held steady.');
});

test('the text colour picker offers theme shades, any code and recent colours', async ({ page, app }) => {
  await page.click(firstLine);
  await page.keyboard.type('Net profit');
  await page.keyboard.press('Shift+Home');
  await page.click('#fmt-color');
  const pop = page.locator('#popover-color');
  await expect(pop.locator('.cp-theme .swatch')).toHaveCount(60);
  await expect(pop.getByRole('button', { name: 'Blue, Lighter 80% #D2DCF7' })).toBeVisible();
  await pop.locator('.cp-code').fill('#0e7490');
  await pop.locator('.cp-code').press('Enter');
  await expect.poll(async () => (await coreDocument(app)).sections[0].blocks[0].content.inlines[0].marks).toEqual({ color: '#0E7490' });

  await page.click('#fmt-color');
  await expect(pop.getByText('Recent colours')).toBeVisible();
  await expect(pop.locator('.swatch[data-color="#0E7490"]').first()).toBeVisible();
});
