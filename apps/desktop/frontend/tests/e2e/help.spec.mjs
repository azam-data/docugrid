// The Help panel (part 6-5): the user guide opens offline beside the work,
// at the page for the panel in use, and every page and picture is there.
import { test, expect } from './fixtures.mjs';

test('F1 opens the guide at the page for the panel in use', async ({ page, app }) => {
  await page.click('#editor .doc-block');
  await page.keyboard.press('F1');
  await expect(page.locator('#help-drawer')).toBeVisible();
  await expect(page.locator('#help-body h1')).toHaveText('Type and format text');
  // The editor keeps its text: the drawer sits beside the work.
  await expect(page.locator('#editor')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('#help-drawer')).toBeHidden();

  await app.workspace('publish');
  await page.keyboard.press('F1');
  await expect(page.locator('#help-body h1')).toHaveText('Export or print a report');
  await page.click('#help-close');
  await expect(page.locator('#help-drawer')).toBeHidden();
});

test('contents, search, links, Back and the ribbon button', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await page.click('#rail-help');
  await expect(page.locator('#help-body h1')).toHaveText('Help');
  await expect(page.locator('#help-body h2')).toHaveText(['Start here', 'Writing', 'Numbers and tables', 'Charts', 'Data', 'Sharing', 'Safety and help']);

  await page.fill('#help-search', 'passphrase keyfile');
  await expect(page.locator('#help-body .help-contents a').first()).toHaveText('Lock a report with a passphrase');
  await page.click('#help-body .help-contents a >> nth=0');
  await expect(page.locator('#help-body h1')).toHaveText('Lock a report with a passphrase');

  await page.fill('#help-search', 'no page holds these zxqv words');
  await expect(page.locator('#help-body')).toContainText('Nothing found');

  await page.click('#help-home');
  await page.click('#help-body a:text-is("Find your way around the screen")');
  await page.click('#help-body a:text-is("Open, save and name your reports")');
  await expect(page.locator('#help-body h1')).toHaveText('Open, save and name your reports');
  await page.click('#help-back');
  await expect(page.locator('#help-body h1')).toHaveText('Find your way around the screen');
  await page.click('#help-body .help-next a');
  await expect(page.locator('#help-body h1')).toHaveText('Your first report, start to finish');

  await page.click('#rail-help');
  await expect(page.locator('#help-drawer')).toBeHidden();
  await page.click('#rtab-document-view');
  await page.locator('#ribbon button:visible', { hasText: 'Help' }).first().click();
  await expect(page.locator('#help-body h1')).toHaveText('Type and format text');
});

test('every page opens and every picture loads from the app', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await page.click('#rail-help');
  const titles = await page.locator('#help-body .help-contents a').allTextContents();
  expect(titles.length).toBeGreaterThanOrEqual(11);
  let pictures = 0;
  for (const title of titles) {
    await page.click('#help-home');
    await page.click(`#help-body .help-contents a:text-is("${title}")`);
    await expect(page.locator('#help-body h1')).toHaveText(title);
    const imgs = page.locator('#help-body img');
    for (let i = 0; i < (await imgs.count()); i += 1) {
      const img = imgs.nth(i);
      await img.scrollIntoViewIfNeeded();
      await expect.poll(() => img.evaluate((el) => el.complete && el.naturalWidth)).toBeGreaterThan(0);
      expect(await img.getAttribute('alt')).not.toBe('');
      pictures += 1;
    }
  }
  expect(pictures).toBeGreaterThanOrEqual(10);

  // A picture opens bigger and closes again. The last page has none, so go to
  // a page that has one.
  await page.click('#help-home');
  await page.click('#help-body .help-contents a:text-is("Find your way around the screen")');
  await page.click('#help-body .help-picture >> nth=0');
  await expect(page.locator('#help-zoom img')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('#help-zoom')).toBeHidden();
});

test('F1 in Calc, Charts and the Data Panel opens their pages', async ({ page, app }) => {
  for (const [panel, title] of [
    ['calc', 'Work with cells in Tables & Calc'],
    ['charts', 'Make a chart'],
    ['data', 'Bring in data'],
  ]) {
    await app.workspace(panel);
    await page.keyboard.press('F1');
    await expect(page.locator('#help-body h1')).toHaveText(title);
    await page.click('#help-close');
  }
});
