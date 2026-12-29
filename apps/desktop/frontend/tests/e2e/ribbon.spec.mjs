// The ribbon: every panel and tab fits small screens with no scroll bar,
// key tips work, Ctrl+F1 folds it, and its buttons reach the same commands.
import { test, expect, coreDocument, fillReport } from './fixtures.mjs';

const PANELS = {
  document: ['home', 'insert', 'layout', 'references', 'review', 'view'],
  calc: ['home', 'formulas', 'view'],
  data: ['home', 'transform', 'combine', 'view'],
  charts: ['home'],
  publish: ['home'],
};

async function noOverflow(page, where) {
  const m = await page.evaluate(async () => {
    // A new window size reaches the ribbon with the next frame drawn.
    await new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(drawn)));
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

test('the search box never covers the tabs, and widens in a narrow window', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  const input = page.locator('#command-text');
  for (const width of [1280, 1024, 700]) {
    await page.setViewportSize({ width, height: 600 });
    const search = await input.boundingBox();
    const last = await page.locator('#rtab-document-view').boundingBox();
    expect(last.x + last.width, `the tabs reach under the search box at ${width}`).toBeLessThanOrEqual(search.x);
  }
  await page.keyboard.press('Alt+q');
  await expect(input).toBeFocused();
  expect((await input.boundingBox()).width).toBeGreaterThan(180);
  await page.keyboard.type('margins');
  await expect(page.locator('#command-list .pick-row').first()).toContainText('Page setup');
  const list = await page.locator('#command-list').boundingBox();
  expect(list.x).toBeGreaterThanOrEqual(0);
  expect(list.x + list.width).toBeLessThanOrEqual(700);
  await page.keyboard.press('Escape');
  await expect(page.locator('#command-list')).toBeHidden();
});

test('commands are found by name and used, or say why not', async ({ page, app }) => {
  await page.click('#editor .doc-section .doc-block');
  await page.keyboard.type('Ribbon');
  await page.keyboard.press('Control+a');
  await page.keyboard.press('Alt+q');
  await page.keyboard.type('bold');
  await page.keyboard.press('Enter');
  await expect(page.locator('#editor strong')).toContainText('Ribbon');
  await expect(page.locator('#command-text')).toHaveValue('');

  await page.keyboard.press('Alt+q');
  await page.keyboard.type('merge below');
  await expect(page.locator('#command-list .pick-row').first()).toContainText('Click in a table on the pages first');
  await page.keyboard.press('Escape');

  // A command of another panel is shown there, not run.
  await page.keyboard.press('Alt+q');
  await page.keyboard.type('name manager');
  await page.keyboard.press('Enter');
  await expect(page.locator('#rtab-calc-formulas')).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('#rpane-calc-formulas .rb-here')).toHaveText(/Name manager/);
  await expect(page.locator('#modal-calc')).toBeHidden();
  await app.workspace('document');
});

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

test.describe('the tabs for what is selected', () => {
  test.use({ startEditor: 'pages' });

  const words = (id, text) => ({ id, content: { type: 'paragraph', inlines: [{ type: 'text', text }] } });
  const tab = (page, id) => page.locator(`#rtab-document-${id}`);
  const blockOf = async (app, type) => (await coreDocument(app)).sections.flatMap((s) => s.blocks).find((b) => b.content.type === type);

  /** Clicks the point (`x`, `y`, in points) of the first page. */
  async function clickPoint(page, x, y) {
    const box = await page.locator('#live-pages .live-page').first().boundingBox();
    const px = 96 / 72;
    await page.mouse.click(box.x + x * px, box.y + y * px);
  }

  async function clickText(app, page, block, slot) {
    const { caret } = await app.ipc({ cmd: 'live_place', block, slot, offset: 0 });
    await clickPoint(page, caret.at.x + 2, (caret.at.top + caret.at.bottom) / 2);
  }

  test('a table brings its own tab, which goes again', async ({ page, app }) => {
    const cells = [['Branch', 'Amount'], ['Dhaka', '120'], ['Sylhet', '45']];
    expect((await app.ipc({ cmd: 'doc_new_table', name: 'Loans', cells, header: true })).kind).toBe('doc_table');
    await fillReport(app, page, [words('p1', 'Loans by branch'), { id: 't1', content: { type: 'table', table: 'Loans' } }]);
    await expect(tab(page, 'table')).toBeHidden();

    await clickText(app, page, 't1', { cell: { row: 1, col: 0 } });
    await expect(tab(page, 'table')).toBeVisible();
    await expect(tab(page, 'home'), 'the open tab stays open').toHaveAttribute('aria-selected', 'true');
    await tab(page, 'table').click();
    for (const size of [{ width: 1024, height: 576 }, { width: 1280, height: 720 }]) {
      await page.setViewportSize(size);
      await noOverflow(page, `document/table at ${size.width}`);
    }

    const rows = async () => (await app.ipc({ cmd: 'live_cell', block: 't1', row: 1, col: 0 })).rows;
    await page.click('#table-row_below');
    await expect.poll(rows).toBe(3);
    await expect(tab(page, 'table')).toHaveAttribute('aria-selected', 'true');
    await page.click('#table-lines-rows');
    await expect(page.locator('#table-lines-rows')).toHaveAttribute('aria-pressed', 'true');
    expect((await blockOf(app, 'table')).content.lines).toBe('rows');

    // A cell still being typed in goes into Calc before the press.
    await clickText(app, page, 't1', { cell: { row: 1, col: 1 } });
    await page.keyboard.press('F2');
    await page.fill('.page-cell-box', '777');
    await page.click('#table-row_above');
    await expect.poll(rows).toBe(4);
    expect((await app.ipc({ cmd: 'live_cell', block: 't1', row: 2, col: 1 })).input).toBe('777');

    await clickText(app, page, 'p1', 'body');
    await expect(tab(page, 'table')).toBeHidden();
    await expect(tab(page, 'home')).toHaveAttribute('aria-selected', 'true');

    // The classic editor selects the table whole, so its cells are left alone.
    await page.click('#rtab-document-view');
    await page.click('#btn-view-classic');
    await page.locator('#editor [data-id="t1"] .embed-toolbar strong').click();
    await expect(tab(page, 'table')).toBeVisible();
    await tab(page, 'table').click();
    await expect(page.locator('#table-row_below')).toBeDisabled();
    await page.click('#table-lines-none');
    await expect.poll(async () => (await blockOf(app, 'table')).content.lines).toBe('none');
  });
});
