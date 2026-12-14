// Phase 4b-4a: the formula helper, the Formulas tab's function library
// and the Insert function box.
import { test, expect } from './fixtures.mjs';

const cell = (page, row, col) => page.locator(`#calc-grid-container td[data-row="${row}"][data-col="${col}"]`);
const editing = (page) => page.locator('#calc-grid-container .excel-cell-input');

test('the formula helper, the function library and Insert function', async ({ page, app }) => {
  await app.ipc({ cmd: 'calc_set_cells', sheet: 'Sheet1', top: 1, left: 1, rows: [['Amount'], ['10'], ['20']] });
  await app.workspace('calc');
  await expect(cell(page, 3, 1)).toHaveText('20');
  const tip = page.locator('#fx-tip');

  await test.step('typing a name lists functions; Tab puts one in and its syntax shows', async () => {
    await cell(page, 5, 1).click();
    await page.keyboard.type('=ROU');
    await expect(tip.locator('.fx-pick').first()).toContainText('ROUND');
    await page.keyboard.press('Tab');
    await expect(editing(page)).toHaveValue('=ROUND(');
    await expect(tip.locator('.fx-syntax')).toContainText('ROUND(number, num_digits)');
    await expect(tip.locator('.fx-arg-now')).toHaveText('number');
    await page.keyboard.type('A2,');
    await expect(tip.locator('.fx-arg-now')).toHaveText('num_digits');
    await page.keyboard.type('0)');
    await page.keyboard.press('Enter');
    await expect(cell(page, 5, 1)).toHaveText('10');
    await expect(tip).toBeHidden();
  });

  await test.step('the Formulas tab lists functions by group, as Excel does', async () => {
    await page.click('#rtab-calc-formulas');
    const pane = page.locator('#rpane-calc-formulas');
    for (const g of ['Financial', 'Logical', 'Text', 'Date & Time', 'Lookup & Reference', 'Math & Trig', 'More functions']) {
      await expect(pane.locator(`[data-label="${g}"]`)).toBeAttached();
    }
    await cell(page, 6, 1).click();
    await pane.locator('[data-label="Math & Trig"]').click();
    await expect(page.locator('#fx-menu')).toBeVisible();
    await page.locator('#fx-menu').getByRole('menuitem', { name: 'SUM', exact: true }).click();
    await expect(page.locator('#fx-menu')).toHaveCount(0);
    await expect(editing(page)).toHaveValue('=SUM()');
    await page.keyboard.type('A2:A3');
    await expect(editing(page)).toHaveValue('=SUM(A2:A3)');
    await page.keyboard.press('Enter');
    await expect(cell(page, 6, 1)).toHaveText('30');

    // More functions opens the other groups.
    await cell(page, 7, 1).click();
    await pane.locator('[data-label="More functions"]').click();
    await page.locator('#fx-menu').getByRole('menuitem', { name: 'Statistical ›' }).click();
    await page.locator('#fx-menu').getByRole('menuitem', { name: 'AVERAGE', exact: true }).click();
    await page.keyboard.type('A2:A3');
    await page.keyboard.press('Enter');
    await expect(cell(page, 7, 1)).toHaveText('15');

    // AutoSum adds up the numbers above.
    await cell(page, 4, 1).click();
    await pane.locator('[data-label="AutoSum"]').click();
    await expect(editing(page)).toHaveValue('=SUM(A2:A3)');
    await page.keyboard.press('Enter');
    await expect(cell(page, 4, 1)).toHaveText('30');
  });

  await test.step('Insert function finds any function and shows its syntax', async () => {
    await cell(page, 8, 1).click();
    await page.keyboard.press('Shift+F3');
    await expect(page.locator('#modal-calc')).toBeVisible();
    await page.locator('#fx-search').fill('vlook');
    await expect(page.locator('#fx-syntax')).toContainText('VLOOKUP(lookup_value, table_array, col_index_num, [range_lookup])');
    await page.click('#fx-insert');
    await expect(page.locator('#modal-calc')).toBeHidden();
    await expect(editing(page)).toHaveValue('=VLOOKUP()');
    await page.keyboard.press('Escape');
    await expect(cell(page, 8, 1)).toHaveText('');
  });
});
