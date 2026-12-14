// Phase 4b-2: Calc essentials — typing in cells, paste, tables, names,
// renames that the report follows, and Calc's own undo.
import { test, expect, coreDocument } from './fixtures.mjs';

const cell = (page, row, col) => page.locator(`#calc-grid-container td[data-row="${row}"][data-col="${col}"]`);

async function typeAt(page, row, col, text) {
  await cell(page, row, col).click();
  await page.keyboard.type(text);
  await page.keyboard.press('Enter');
}

async function confirmDialog(page) {
  await page.locator('#modal-calc-card .modal-footer button').last().click();
  await expect(page.locator('#modal-calc')).toBeHidden();
}

test('type in cells, make a table, name a cell and undo', async ({ page, app }) => {
  await app.workspace('calc');
  await expect(page.locator('#calc-grid-container table')).toBeVisible();

  // Typing goes straight into the selected cell; Enter moves down.
  await typeAt(page, 1, 1, 'Item');
  await expect(cell(page, 1, 1)).toHaveText('Item');
  await expect(page.locator('#calc-cell-ref')).toHaveValue('A2');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.type('Amount');
  await page.keyboard.press('Tab');
  await expect(cell(page, 1, 2)).toHaveText('Amount');

  // A block of cells goes in as one paste.
  await cell(page, 2, 1).click();
  await page.evaluate(() => {
    const data = new DataTransfer();
    data.setData('text/plain', 'Cash\t10\r\nLoans\t20\r\n');
    document.getElementById('calc-grid-container').dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true }));
  });
  await expect(cell(page, 3, 2)).toHaveText('20');

  // Make A1:B3 a table.
  await cell(page, 1, 1).click();
  await cell(page, 3, 2).click({ modifiers: ['Shift'] });
  await expect(page.locator('#calc-cell-ref')).toHaveValue('A1:B3');
  await page.click('#rtab-calc-insert');
  await page.getByRole('button', { name: 'Table', exact: true }).click();
  await page.fill('#cd-name', 'Sales');
  await confirmDialog(page);
  await expect(page.locator('#nav-shown-tables')).toContainText('Sales (2)');

  // Name a cell from the name box.
  await cell(page, 3, 2).click();
  await page.fill('#calc-cell-ref', 'LoanTotal');
  await page.press('#calc-cell-ref', 'Enter');
  await expect(page.locator('#nav-names')).toContainText('LoanTotal');

  // Bold shows in the grid.
  await cell(page, 2, 1).click();
  await page.keyboard.press('Control+b');
  await expect(cell(page, 2, 1)).toHaveCSS('font-weight', '700');

  // Undo walks back through Calc's own steps, newest first.
  await expect(page.locator('#btn-undo')).toHaveAttribute('title', /Format cells/);
  await page.click('#btn-undo');
  await expect(cell(page, 2, 1)).not.toHaveCSS('font-weight', '700');
  await page.click('#btn-undo');
  await expect(page.locator('#nav-names')).not.toContainText('LoanTotal');
  await page.click('#btn-redo');
  await expect(page.locator('#nav-names')).toContainText('LoanTotal');
});

test('renaming a table rewrites the report in the same step', async ({ page, app }) => {
  // Set up through the app core, as the UI would.
  await app.ipc({ cmd: 'calc_set_cells', sheet: 'Sheet1', top: 1, left: 1, rows: [['Item', 'Amount'], ['Cash', '10']] });
  await app.ipc({ cmd: 'calc_create_table', sheet: 'Sheet1', name: 'Sales', range: { top: 1, left: 1, bottom: 2, right: 2 }, header: true });
  const doc = await app.ipc({ cmd: 'document' });
  const section = doc.document.sections[0].id;
  await app.ipc({
    cmd: 'edit',
    label: 'Insert',
    commands: [
      {
        op: 'insert_block',
        section,
        index: 0,
        block: { id: 'b000000000000000000000009', content: { type: 'paragraph', inlines: [{ type: 'data_pill', reference: 'Sales[Amount]' }] } },
      },
    ],
  });

  await app.workspace('calc');
  await cell(page, 2, 1).click();
  await page.click('#rtab-calc-table');
  await page.getByRole('button', { name: 'Rename', exact: true }).click();
  await expect(page.locator('#modal-calc-card')).toContainText('Sales is used in 1 sentence');
  await page.fill('#cd-name', 'Revenue');
  await confirmDialog(page);
  await expect(page.locator('#nav-shown-tables')).toContainText('Revenue');
  expect(JSON.stringify((await coreDocument(app)).sections)).toContain('Revenue[Amount]');

  // One undo puts both back.
  await page.click('#btn-undo');
  await expect(page.locator('#nav-shown-tables')).toContainText('Sales');
  expect(JSON.stringify((await coreDocument(app)).sections)).toContain('Sales[Amount]');
});
