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

// Phase 4b-3: clicking cells into a formula, drag to select, the colour
// picker, and Calc formats showing in the report's table view.
test('point at cells in a formula, drag to select, fill colour in the report', async ({ page, app }) => {
  await app.ipc({ cmd: 'calc_set_cells', sheet: 'Sheet1', top: 1, left: 1, rows: [['Item', 'Amount'], ['Cash', '10'], ['Loans', '20']] });
  await app.ipc({ cmd: 'calc_create_table', sheet: 'Sheet1', name: 'Sales', range: { top: 1, left: 1, bottom: 3, right: 2 }, header: true });
  await app.workspace('calc');
  await expect(cell(page, 3, 2)).toHaveText('20');

  // Put the table in the report first.
  await cell(page, 2, 1).click();
  await page.getByRole('button', { name: 'Insert this table in the report' }).click();
  await expect(page.locator('#editor .embed-table')).toContainText('Cash');
  await app.workspace('calc');

  // =, click B2, +, click B3, Enter.
  await cell(page, 5, 2).click();
  await page.keyboard.type('=');
  await cell(page, 2, 2).click();
  await expect(page.locator('#calc-formula-display')).toHaveValue('=B2');
  await page.keyboard.type('+');
  await cell(page, 3, 2).click();
  await expect(page.locator('#calc-formula-display')).toHaveValue('=B2+B3');
  await page.keyboard.press('Enter');
  await expect(cell(page, 5, 2)).toHaveText('30');

  // Dragging over cells puts a range in the formula.
  await cell(page, 6, 2).click();
  await page.keyboard.type('=SUM(');
  await cell(page, 2, 2).hover();
  await page.mouse.down();
  await cell(page, 3, 2).hover();
  await page.mouse.up();
  await expect(page.locator('#calc-formula-display')).toHaveValue('=SUM(B2:B3');
  await page.keyboard.type(')');
  await page.keyboard.press('Enter');
  await expect(cell(page, 6, 2)).toHaveText('30');

  // Dragging with no formula open selects a range.
  await cell(page, 2, 1).hover();
  await page.mouse.down();
  await cell(page, 3, 2).hover();
  await page.mouse.up();
  await expect(page.locator('#calc-cell-ref')).toHaveValue('A2:B3');

  // Fill colour comes from a picker, not a typed code.
  await page.click('#rtab-calc-home');
  await page.locator('#rpane-calc-home [data-label="Fill"]').click();
  await expect(page.locator('#modal-calc .cp-theme .swatch')).toHaveCount(60);
  await page.locator('#modal-calc').getByRole('button', { name: 'Yellow #FFFF00' }).click();
  await expect(page.locator('#modal-calc')).toBeHidden();
  await expect(cell(page, 2, 1)).toHaveCSS('background-color', 'rgb(255, 255, 0)');
  await cell(page, 3, 1).click();
  await page.keyboard.press('Control+i');
  await expect(cell(page, 3, 1)).toHaveCSS('font-style', 'italic');

  // The report's table view shows the same formats.
  await app.workspace('document');
  const td = page.locator('#editor .embed-table td');
  await expect(td.first()).toHaveCSS('background-color', 'rgb(255, 255, 0)');
  await expect(page.locator('#editor .embed-table td', { hasText: 'Loans' })).toHaveCSS('font-style', 'italic');
});

// Phase 11 part 1: copy and cut keep formulas; the Paste menu.
test('copy, cut and paste keep formulas', async ({ page, app }) => {
  await app.workspace('calc');
  await typeAt(page, 1, 1, '2');
  await typeAt(page, 1, 2, '=A1*10');
  await expect(cell(page, 1, 2)).toHaveText('20');

  const clipEvent = (type, text) =>
    page.evaluate(
      ([type, text]) => {
        const data = new DataTransfer();
        if (text !== null) data.setData('text/plain', text);
        document.getElementById('calc-grid-container').dispatchEvent(new ClipboardEvent(type, { clipboardData: data, bubbles: true }));
        return data.getData('text/plain');
      },
      [type, text],
    );

  // Copy A1:B1: other apps get the shown text; the cells are marked.
  await cell(page, 1, 1).click();
  await cell(page, 1, 2).click({ modifiers: ['Shift'] });
  expect(await clipEvent('copy', null)).toBe('2\t20');
  await expect(cell(page, 1, 2)).toHaveClass(/cell-copied/);

  // Ctrl+V with the same text pastes the formula, moved.
  await cell(page, 3, 1).click();
  await clipEvent('paste', '2\t20\r\n');
  await expect(cell(page, 3, 2)).toHaveAttribute('title', '=A3*10');
  await expect(cell(page, 3, 2)).toHaveText('20');

  // The Paste button: values only, then transposed.
  await cell(page, 5, 1).click();
  await page.getByRole('button', { name: 'Paste', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Values only' }).click();
  await expect(cell(page, 5, 2)).toHaveText('20');
  await expect(cell(page, 5, 2)).not.toHaveAttribute('title', /=/);
  await cell(page, 7, 1).click();
  await page.keyboard.press('Control+Alt+v');
  await page.getByRole('menuitem', { name: 'Transpose' }).click();
  await expect(cell(page, 8, 1)).toHaveAttribute('title', '=A7*10');

  // Text from elsewhere still pastes as text.
  await cell(page, 10, 1).click();
  await clipEvent('paste', 'x');
  await expect(cell(page, 10, 1)).toHaveText('x');
  await expect(cell(page, 1, 2)).not.toHaveClass(/cell-copied/);

  // Cut keeps the cell until the paste, then moves it unchanged.
  await cell(page, 1, 2).click();
  await clipEvent('cut', null);
  await expect(cell(page, 1, 2)).toHaveClass(/cell-cut/);
  await expect(cell(page, 1, 2)).toHaveText('20');
  await cell(page, 1, 4).click();
  await clipEvent('paste', '20');
  await expect(cell(page, 1, 4)).toHaveAttribute('title', '=A1*10');
  await expect(cell(page, 1, 2)).toHaveText('');
  await expect(page.locator('#btn-undo')).toHaveAttribute('title', /Move cells in Calc/);

  // Escape drops a copy.
  await cell(page, 1, 1).click();
  await clipEvent('copy', null);
  await expect(cell(page, 1, 1)).toHaveClass(/cell-copied/);
  await page.keyboard.press('Escape');
  await expect(cell(page, 1, 1)).not.toHaveClass(/cell-copied/);
});
