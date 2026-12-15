// The ribbon: every panel and tab fits small screens with no scroll bar,
// key tips work, Ctrl+F1 folds it, and its buttons reach the same commands.
import { test, expect } from './fixtures.mjs';

const PANELS = {
  document: ['home', 'insert', 'layout', 'review', 'view'],
  calc: ['home', 'formulas', 'view'],
  data: ['home', 'transform', 'combine', 'view'],
  charts: ['home'],
  publish: ['home'],
};

async function noOverflow(page, where) {
  const m = await page.evaluate(() => {
    const pane = [...document.querySelectorAll('.rpane')].find((p) => p.offsetParent !== null);
    const top = document.querySelector('.topbar');
    return {
      pane: pane ? pane.scrollWidth - pane.clientWidth : -1,
      top: top.scrollWidth - top.clientWidth,
      page: document.documentElement.scrollWidth - window.innerWidth,
      height: document.getElementById('ribbon').getBoundingClientRect().height,
    };
  });
  expect(m.pane, `${where}: ribbon is wider than the window`).toBeLessThanOrEqual(1);
  expect(m.pane, `${where}: no ribbon pane shown`).toBeGreaterThanOrEqual(0);
  expect(m.top, `${where}: top bar is wider than the window`).toBeLessThanOrEqual(1);
  expect(m.page, `${where}: the page scrolls sideways`).toBeLessThanOrEqual(0);
  expect(Math.round(m.height), `${where}: ribbon height`).toBe(88);
}

for (const size of [
  { width: 1280, height: 720 },
  { width: 1024, height: 576 },
]) {
  test(`every ribbon tab fits ${size.width}x${size.height}`, async ({ page, app }) => {
    await page.setViewportSize(size);
    for (const [panel, tabs] of Object.entries(PANELS)) {
      await app.workspace(panel);
      for (const tab of tabs) {
        await page.click(`#rtab-${panel}-${tab}`);
        await expect(page.locator(`#rpane-${panel}-${tab}`)).toBeVisible();
        await noOverflow(page, `${panel}/${tab} at ${size.width}`);
      }
    }
  });
}

test('a narrow window folds groups into drop-downs that still work', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await page.setViewportSize({ width: 520, height: 600 });
  const pane = page.locator('#rpane-document-home');
  await expect(pane).toBeVisible();
  const over = await pane.evaluate((p) => p.scrollWidth - p.clientWidth);
  expect(over, 'the Home tab scrolls at 520 px').toBeLessThanOrEqual(1);
  const fold = pane.locator('.rg.folded .rg-fold').first();
  await expect(fold).toBeVisible();
  await fold.click();
  await expect(pane.locator('.rg-pop')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(pane.locator('.rg-pop')).toHaveCount(0);
});

test('Alt shows key tips and Ctrl+F1 folds the ribbon', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await page.keyboard.press('Alt');
  await expect(page.locator('#rtab-document-insert')).toHaveAttribute('data-tip', 'N');
  await page.keyboard.press('n');
  await expect(page.locator('#rpane-document-insert')).toBeVisible();
  await expect(page.locator('#ins-table')).toHaveAttribute('data-tip', /[A-Z0-9]/);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(page.locator('#ribbon [data-tip]')).toHaveCount(0);

  await page.keyboard.press('Control+F1');
  await expect(page.locator('#ribbon')).toHaveClass(/minimized/);
  await expect(page.locator('#rpane-document-insert')).toBeHidden();
  await page.keyboard.press('Control+F1');
  await expect(page.locator('#rpane-document-insert')).toBeVisible();
});

test('ribbon buttons run the same commands as before', async ({ page, app }) => {
  // Formatting from the Home tab still reaches the editor.
  await page.click('#editor .doc-section .doc-block');
  await page.keyboard.type('Ribbon');
  await page.keyboard.press('Control+a');
  await page.click('#fmt-bold');
  await expect(page.locator('#editor strong')).toContainText('Ribbon');
  // A Data Transform button opens the same step form as the step list.
  await app.workspace('data');
  await page.click('#rtab-data-home');
  await page.click('#rpane-data-home [data-label="Paste"]');
  await page.fill('#paste-name', 'Deposits');
  await page.fill('#paste-text', 'Branch,Amount\nDhaka,120\nSylhet,45\n');
  await page.click('#paste-ok');
  await expect(page.locator('#duckdb-row-header')).toContainText('2 rows');
  await page.click('#rtab-data-transform');
  await page.click('#rpane-data-transform [data-label="Sort"]');
  await expect(page.locator('#step-form')).toBeVisible();
});
