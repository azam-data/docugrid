import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { test, expect, coreDocument } from './fixtures.mjs';

const DEPOSITS = 'Branch,Amount\nDhaka,120\nChittagong,80\nSylhet,45\n';

async function pasteData(page, name, text) {
  await page.click('#btn-paste-data');
  await page.fill('#paste-name', name);
  await page.fill('#paste-text', text);
  await page.click('#paste-ok');
  await expect(page.locator('#modal-paste')).toBeHidden();
}

async function sendToCalc(page, table, button = '#btn-send-to-calc') {
  await page.click(button);
  await page.fill('#prompt-input', table);
  await page.click('#prompt-ok');
}

test('data steps, Send to Calc, a data pill and a chart', async ({ page, app }) => {
  await app.workspace('data');
  await pasteData(page, 'Deposits', DEPOSITS);
  await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');
  await expect(page.locator('#duckdb-grid-container')).toContainText('Chittagong');

  // Applied Steps: sort by Amount, ascending.
  await page.selectOption('#step-add', 'sort');
  await page.selectOption('#sf-col', 'Amount');
  await page.click('#step-form-add');
  await expect(page.locator('#applied-steps-list')).toContainText('Amount');
  await expect(page.locator('#duckdb-grid-container tbody tr').first()).toContainText('Sylhet');

  await sendToCalc(page, 'Deposits');
  await expect(page.locator('#toast-container')).toContainText('Sent 3 rows to Calc table Deposits');

  // Calc shows the table, and the impact panel says where it comes from.
  await app.workspace('calc');
  await page.locator('#nav-shown-tables .table-nav-item', { hasText: 'Deposits' }).first().click();
  await expect(page.locator('#calc-grid-container')).toContainText('Sylhet');
  await page.locator('#calc-grid-container td[data-row="2"][data-col="1"]').click();
  await page.locator('#calc-grid-container td[data-row="4"][data-col="2"]').click({ modifiers: ['Shift'] });
  await expect(page.locator('#calc-impact-list')).toContainText('Data Panel');

  // Chart Creator from the selection, inserted into the report.
  await page.click('#btn-chart-from-selection');
  await expect(page.locator('#chart-creator-drawer')).toBeVisible();
  await expect(page.locator('#cc-source')).toHaveValue('Deposits');
  await expect(page.locator('#cc-live-preview img')).toBeVisible();
  await page.fill('#cc-title', 'Deposits by branch');
  await page.click('#cc-submit-btn');
  await expect(page.locator('#view-document')).toBeVisible();
  await expect(page.locator('#editor img[data-chart]')).toBeVisible();

  // A data pill bound to a Calc cell shows its live value.
  await page.locator('#editor .doc-block').last().click();
  await page.keyboard.type('Sylhet holds ');
  await page.keyboard.type('=');
  await expect(page.locator('#popover-value')).toBeVisible();
  await page.fill('#val-ref', 'Deposits!B2');
  await expect(page.locator('#val-result')).toContainText('45');
  await page.click('#val-insert');
  await expect(page.locator('#editor .data-pill')).toContainText('45');

  await expect.poll(async () => {
    const doc = await coreDocument(app);
    const blocks = doc.sections.flatMap((s) => s.blocks);
    return {
      chart: blocks.some((b) => b.content.type === 'chart'),
      pill: blocks.some((b) => (b.content.inlines || []).some((i) => i.type === 'data_pill' && i.reference === 'Deposits!B2')),
    };
  }).toEqual({ chart: true, pill: true });
});

test('Send to Calc stops above 50,000 rows', async ({ page, app }) => {
  const file = path.join(app.scratch, 'loans.csv');
  const rows = ['Loan,Amount'];
  for (let i = 0; i < 50_001; i++) rows.push(`L${i},${i}`);
  writeFileSync(file, `${rows.join('\n')}\n`);
  await app.workspace('data');
  await app.pick('open', file);
  await page.click('[data-add-source="csv"]');
  await page.locator('#modal-data-card .modal-footer button', { hasText: 'Add file' }).click();
  await expect(page.locator('#duckdb-row-header')).toContainText('50,001 rows');
  await sendToCalc(page, 'Loans');
  await expect(page.locator('#modal-row-guard')).toBeVisible();
  await expect(page.locator('#row-guard-msg')).toContainText('50,000');
});

// Phase 4b-3: Merge with a match count, switching steps off, previews at a
// step, editing and moving steps.
const stepCard = (page, i) => page.locator(`#applied-steps-list .step-card[data-step="${i}"]`);
const stepAction = (page, i, label) => stepCard(page, i).locator(`.step-actions button[aria-label="${label}"]`);

test('merge with a match count, then switch, edit, move and preview steps', async ({ page, app }) => {
  await app.workspace('data');
  await test.step('paste two sources', async () => {
    await pasteData(page, 'Regions', 'Branch,Region\nDhaka,Central\nSylhet,North\n');
    await pasteData(page, 'Deposits', DEPOSITS);
    await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');
  });

  await test.step('merge Deposits with Regions on Branch', async () => {
    await page.selectOption('#step-add', 'join');
    await expect(page.locator('#sf-bring-cols')).toBeVisible();
    await page.click('#step-form-add');
    await expect(stepCard(page, 0)).toContainText('Merge');
    await expect(stepCard(page, 0)).toContainText('2 of 3 rows matched, 1 did not');
    await expect(page.locator('#duckdb-grid-container')).toContainText('Central');
  });

  await test.step('switch the merge off and on', async () => {
    await stepAction(page, 0, 'Switch off').click();
    await expect(stepCard(page, 0)).toHaveClass(/off/);
    await expect(page.locator('#duckdb-grid-container')).not.toContainText('Central');
    await stepAction(page, 0, 'Switch on').click();
    await expect(page.locator('#duckdb-grid-container')).toContainText('Central');
  });

  await test.step('add a sort, edit it and move it up', async () => {
    await page.selectOption('#step-add', 'sort');
    await page.selectOption('#sf-col', 'Amount');
    await page.click('#step-form-add');
    await expect(page.locator('#duckdb-grid-container tbody tr').first()).toContainText('Sylhet');
    await stepAction(page, 1, 'Edit this step').click();
    await expect(page.locator('#step-form-add')).toHaveText('Save step');
    await expect(page.locator('#sf-col')).toHaveValue('Amount');
    await page.check('#sf-desc');
    await page.click('#step-form-add');
    await expect(page.locator('#duckdb-grid-container tbody tr').first()).toContainText('Dhaka');
    await stepAction(page, 1, 'Move up').click();
    await expect(stepCard(page, 0)).toContainText('Sort');
    await expect(stepCard(page, 1)).toContainText('Merge');
  });

  await test.step('preview before any step, then all steps', async () => {
    await page.locator('#applied-steps-list .step-card').first().click();
    await expect(page.locator('#duckdb-row-header')).toContainText('before any step');
    await expect(page.locator('#duckdb-grid-container')).not.toContainText('Central');
    await page.click('#btn-show-all-steps');
    await expect(page.locator('#duckdb-grid-container')).toContainText('Central');
  });
});

// Phase 4b-3: Summarise columns, the pivot table builder and a Calc table
// as a source.
test('summarise columns, pivot table builder and a Calc table source', async ({ page, app }) => {
  await app.workspace('data');
  await pasteData(page, 'Sales', 'Branch,Month,Amount\nDhaka,Jan,10\nDhaka,Feb,20\nSylhet,Jan,5\n');
  await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');

  await test.step('summarise columns', async () => {
    await page.click('#btn-data-summary');
    await expect(page.locator('#dd-summary')).toContainText('Month');
    await expect(page.locator('#dd-summary tbody tr').first()).toContainText('Branch');
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Close' }).click();
    await expect(page.locator('#modal-data')).toBeHidden();
  });

  await test.step('pivot table: pick fields into Filters, Rows, Columns and Values', async () => {
    await page.click('#btn-pivot-builder');
    await expect(page.locator('#pb-source')).toHaveValue(/./);
    await expect(page.locator('#pb-name')).toHaveValue('Pivot of Sales');
    const field = (label) => page.locator(`#pb-fields button[aria-label="${label}"]`);
    await expect(field('Add Branch to Rows')).toBeVisible();
    // One letter per area, each in its own colour, so field names keep the room.
    for (const [area, letter] of [['Filters', 'F'], ['Rows', 'R'], ['Columns', 'C'], ['Values', 'V']]) {
      await expect(field(`Add Branch to ${area}`)).toHaveText(letter);
    }
    const colours = await page.locator('#pb-fields .pb-field').first().locator('button').evaluateAll((bs) => bs.map((b) => getComputedStyle(b).backgroundColor));
    expect(new Set(colours).size).toBe(4);
    // Nothing is in Rows until it is picked, and a pick can be taken back.
    await expect(page.locator('#pb-rows')).toContainText('None');
    await field('Add Amount to Rows').click();
    await page.locator('#pb-rows button[aria-label="Remove Amount from Rows"]').click();
    await expect(page.locator('#pb-rows')).toContainText('None');
    await field('Add Branch to Rows').click();
    await field('Add Month to Columns').click();
    await field('Add Amount to Values').click();
    await field('Add Amount to Values').click();
    await page.locator('#pb-values select[aria-label="Summary for Amount"]').nth(1).selectOption('count');
    // Totals are on for a new pivot; the sum gets a number format.
    await expect(page.locator('#pb-totals')).toHaveValue('grand');
    await expect(page.locator('#pb-subtotals-top')).toBeHidden();
    // One field in Rows has no groups, so no layout to choose.
    await expect(page.locator('#pb-form')).toBeHidden();
    await expect(page.locator('#pb-total-column')).toBeChecked();
    await page.selectOption('#pb-values select[aria-label="Number format for Sum of Amount"]', 'number');
    await field('Add Branch to Filters').click();
    await page.locator('#pb-filters input[aria-label="Keep Sylhet"]').uncheck();
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Create pivot table' }).click();
    await expect(page.locator('#modal-data')).toBeHidden();
    await expect(page.locator('#data-source-list')).toContainText('Pivot of Sales');
    const head = page.locator('#duckdb-grid-container thead');
    await expect(head).toContainText('Feb · Sum of Amount');
    await expect(head).toContainText('Jan · Count of Amount');
    await expect(page.locator('#duckdb-grid-container tbody tr').first()).toContainText('Dhaka');
    await expect(page.locator('#duckdb-grid-container tbody tr').first()).toContainText('20');
    await expect(page.locator('#duckdb-grid-container')).not.toContainText('Sylhet');
    await expect(head).toContainText('Total · Sum of Amount');
    await expect(page.locator('#duckdb-grid-container tbody tr').last()).toContainText('Total');
    // Edit pivot opens it with the same choices.
    await page.click('#btn-edit-pivot');
    await expect(page.locator('#pb-values select[aria-label="Number format for Sum of Amount"]')).toHaveValue('number');
    await expect(page.locator('#pb-total-column')).toBeChecked();
    await expect(page.locator('#pb-totals')).toHaveValue('grand');
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
    await expect(page.locator('#modal-data')).toBeHidden();
    // A running total along the months, and the last amount of each.
    await page.click('#btn-edit-pivot');
    await page.locator('#pb-values select[aria-label="Summary for Amount"]').nth(1).selectOption('last');
    await page.locator('#pb-values .pb-show').first().selectOption('running_total');
    await expect(page.locator('#pb-values .pb-show-field')).toHaveValue('Month');
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Save pivot' }).click();
    await expect(page.locator('#modal-data')).toBeHidden();
    await expect(head).toContainText('Jan · Sum of Amount as running total in Month');
    await expect(head).toContainText('Jan · Last of Amount');
    await expect(page.locator('#duckdb-grid-container tbody tr').first()).toContainText('30');
    // January comes before February, the largest branch first, and only the largest.
    const headers = await head.locator('th').allInnerTexts();
    expect(headers.findIndex((t) => t.includes('Jan ·'))).toBeLessThan(headers.findIndex((t) => t.includes('Feb ·')));
    await page.click('#btn-edit-pivot');
    await page.selectOption('#pb-rows select[aria-label="Order of Branch"]', 'Branch by Sum of Amount');
    await page.fill('#pb-conditions .pb-cond-a', '1');
    await page.click('#pb-conditions button[aria-label="Add this condition"]');
    await expect(page.locator('#pb-conditions .pb-condition')).toHaveText(/Branch top 1 by Sum of Amount/);
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Save pivot' }).click();
    await expect(page.locator('#modal-data')).toBeHidden();
    await expect(page.locator('#duckdb-grid-container tbody tr').first()).toContainText('Dhaka');
    await page.click('#btn-edit-pivot');
    await expect(page.locator('#pb-rows select[aria-label="Order of Branch"]')).toHaveValue('Branch by Sum of Amount');
    await page.click('#pb-conditions button[aria-label="Remove the condition Branch top 1 by Sum of Amount"]');
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Save pivot' }).click();
    await expect(page.locator('#modal-data')).toBeHidden();
  });

  await test.step('a calculated field is worked out from the sums', async () => {
    await page.click('#btn-edit-pivot');
    await page.fill('.pb-calc-name', 'Double');
    await page.fill('.pb-calc-text', 'Amount * 2');
    await page.click('button[aria-label="Add or change this calculated field"]');
    await expect(page.locator('#pb-values')).toContainText('Double');
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Save pivot' }).click();
    await expect(page.locator('#modal-data')).toBeHidden();
    await expect(page.locator('#duckdb-grid-container thead')).toContainText('Total · Double');
    await expect(page.locator('#duckdb-grid-container tbody tr').first()).toContainText('40');
    // Taken out again, so that the steps below see the pivot as it was.
    await page.click('#btn-edit-pivot');
    await page.click('button[aria-label="Remove the calculated field Double"]');
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Save pivot' }).click();
    await expect(page.locator('#modal-data')).toBeHidden();
  });

  await test.step('send the pivot to Calc and use it as a source', async () => {
    await sendToCalc(page, 'SalesPivot');
    await expect(page.locator('#toast-container')).toContainText('Calc table SalesPivot');
    await page.click('#btn-add-calc-source');
    await page.selectOption('#dd-calc-table', 'SalesPivot');
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Use table' }).click();
    await expect(page.locator('#data-source-list')).toContainText('Calc: SalesPivot');
    await expect(page.locator('#duckdb-grid-container')).toContainText('Dhaka');
  });

  await test.step('a double-click on a figure in Calc shows the rows behind it', async () => {
    const { tables } = await app.ipc({ cmd: 'calc_overview' });
    const t = tables.find((x) => x.name === 'SalesPivot');
    const at = (col) => page.locator(`#calc-grid-container td[data-row="${t.header_row + 1}"][data-col="${col}"]`);
    await app.workspace('calc');
    await page.locator('#nav-shown-tables .table-nav-item', { hasText: 'SalesPivot' }).first().click();
    await at(t.left_col + t.columns.length - 1).dblclick();
    await expect(page.locator('#modal-calc-title')).toContainText('Rows behind');
    await expect(page.locator('.rows-behind-grid')).toContainText('Dhaka');
    await page.locator('#modal-calc-card button', { hasText: 'Close' }).click();
    // A label is edited, as before.
    await at(t.left_col).dblclick();
    await expect(page.locator('#calc-grid-container .excel-cell-input')).toBeVisible();
    await page.keyboard.press('Escape');
    await app.workspace('data');
  });

  await test.step('fold the Sources list and show it again', async () => {
    await page.click('#data-sources-panel button[aria-label="Fold the Sources list"]');
    await expect(page.locator('#data-sources-panel')).toHaveClass(/folded/);
    await page.click('#data-sources-panel button[aria-label="Show the Sources list"]');
    await expect(page.locator('#data-sources-panel')).not.toHaveClass(/folded/);
  });
});

test('pivot chart from the builder, chart names, and Edit pivot', async ({ page, app }) => {
  await app.workspace('data');
  await pasteData(page, 'Sales', 'Branch,Month,Amount\nDhaka,Jan,10\nDhaka,Feb,20\nSylhet,Jan,5\n');
  const field = (label) => page.locator(`#pb-fields button[aria-label="${label}"]`);
  const footer = (text) => page.locator('#modal-data-card .modal-footer button', { hasText: text });

  await test.step('Create pivot chart opens the Chart Creator on the new view', async () => {
    await page.click('#btn-pivot-builder');
    await field('Add Branch to Rows').click();
    await field('Add Amount to Values').click();
    await page.fill('#pb-name', 'Sales by branch');
    await footer('Create pivot chart').click();
    await expect(page.locator('#chart-creator-drawer')).toBeVisible();
    await expect(page.locator('#cc-source')).toHaveValue(/^view:/);
    await expect(page.locator('#cc-name')).toHaveValue('Sales by branch');
    await expect(page.locator('#cc-category')).toHaveValue('Branch');
    await expect(page.locator('#cc-edit-pivot')).toBeVisible();
    // The grand total row is found and left out by default.
    await expect(page.locator('#cc-totals-row')).toBeVisible();
    await expect(page.locator('#cc-skip-totals')).toBeChecked();
    await expect(page.locator('#cc-live-preview img')).toBeVisible();
    await page.click('#cc-submit-btn');
    await expect(page.locator('#editor img[data-chart]')).toBeVisible();
  });

  const chartId = await page.locator('#editor img[data-chart]').first().getAttribute('data-chart');
  const chart = async () => app.ipc({ cmd: 'chart_get', id: chartId });
  let info = await chart();
  expect(info.spec.name).toBe('Sales by branch');
  expect(info.binding.view).toMatch(/./);
  expect(info.spec.categories).toEqual(['Dhaka', 'Sylhet']);

  await test.step('Edit pivot keeps the layout and the chart follows', async () => {
    await app.workspace('data');
    await page.locator('#data-source-list .table-nav-item', { hasText: 'Sales by branch' }).click();
    await page.click('#btn-edit-pivot');
    await expect(page.locator('#modal-data-title')).toHaveText('Edit pivot');
    await expect(page.locator('#pb-name')).toHaveValue('Sales by branch');
    await expect(page.locator('#pb-rows')).toContainText('Branch');
    await expect(page.locator('#pb-values')).toContainText('Amount');
    await field('Add Branch to Filters').click();
    await page.locator('#pb-filters input[aria-label="Keep Sylhet"]').uncheck();
    await footer('Save pivot').click();
    await expect(page.locator('#modal-data')).toBeHidden();
    await expect(page.locator('#duckdb-grid-container')).not.toContainText('Sylhet');
    await expect.poll(async () => (await chart()).spec.categories).toEqual(['Dhaka']);
    // Opened again, the filter is still there with Sylhet left out.
    await page.click('#btn-edit-pivot');
    await expect(page.locator('#pb-filters input[aria-label="Keep Sylhet"]')).not.toBeChecked();
    await expect(page.locator('#pb-filters input[aria-label="Keep Dhaka"]')).toBeChecked();
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
  });

  await test.step('Edit chart starts from the stored chart, and a rename is kept', async () => {
    await app.workspace('document');
    await page.locator('#editor .embed-frame', { has: page.locator('img[data-chart]') }).getByRole('button', { name: 'Edit chart' }).click();
    await expect(page.locator('#cc-heading')).toHaveText('Edit chart');
    await expect(page.locator('#cc-source')).toHaveValue(`view:${info.binding.view}`);
    await expect(page.locator('#cc-name')).toHaveValue('Sales by branch');
    await expect(page.locator('#cc-category')).toHaveValue('Branch');
    await expect(page.locator('#cc-live-preview img')).toBeVisible();
    await page.fill('#cc-name', 'Dhaka sales');
    await expect(page.locator('#cc-submit-btn')).toBeEnabled();
    await page.click('#cc-submit-btn');
    await expect(page.locator('#chart-creator-drawer')).toBeHidden();
    await expect.poll(async () => (await chart()).spec.name).toBe('Dhaka sales');
  });
});

// Phase 4b-6a: a read-only SQL box over the Data panel's views.
test('SQL query reads views and refuses what it cannot check', async ({ page, app }) => {
  await app.workspace('data');
  await pasteData(page, 'Sales', 'Branch,Amount\nDhaka,10\nDhaka,20\nSylhet,5\n');
  await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');
  await page.click('#rtab-data-editors');
  await page.locator('#rpane-data-editors .rb[data-label="SQL Editor"]').click();
  await expect(page.locator('#dd-sql-tables')).toContainText('sales');
  const runButton = page.locator('#modal-data-card .modal-footer button', { hasText: 'Run' });

  await test.step('a read runs and shows its rows', async () => {
    await page.fill('#dd-sql', 'select Branch, sum(Amount) as total from ');
    await page.locator('#dd-sql-tables button', { hasText: 'sales' }).click();
    await page.locator('#dd-sql').press('End');
    await page.keyboard.type(' group by Branch order by total desc');
    await page.locator('#dd-sql').press('Control+Enter');
    await expect(page.locator('#dd-sql-status')).toContainText('2 rows');
    await expect(page.locator('#dd-sql-result thead')).toContainText('total');
    await expect(page.locator('#dd-sql-result tbody tr').first()).toContainText('Dhaka');
    await expect(page.locator('#dd-sql-result tbody tr').first()).toContainText('30');
  });

  await test.step('changes and file reads are refused', async () => {
    for (const bad of ['drop table sales', "select * from read_csv('x.csv')", "copy sales to 'out.csv'"]) {
      await page.fill('#dd-sql', bad);
      await runButton.click();
      await expect(page.locator('#dd-sql-status')).toHaveClass(/sql-error/);
      await expect(page.locator('#dd-sql-result')).toBeEmpty();
    }
  });

  await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
  await expect(page.locator('#modal-data')).toBeHidden();
});

// Phase 4b-6b-1: SQL tables you make and change, with a change log and undo.
test('SQL makes and changes its own tables, logs and undoes changes', async ({ page, app }) => {
  await app.workspace('data');
  await pasteData(page, 'Sales', 'Branch,Amount\nDhaka,10\nDhaka,20\nSylhet,5\n');
  await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');
  await page.click('#rtab-data-editors');
  await page.locator('#rpane-data-editors .rb[data-label="SQL Editor"]').click();
  const status = page.locator('#dd-sql-status');
  const run = async (sql) => {
    await page.fill('#dd-sql', sql);
    await page.locator('#dd-sql').press('Control+Enter');
  };
  await expect(page.locator('#dd-sql-undo')).toBeDisabled();

  await test.step('create a SQL table from a view', async () => {
    await run('create table totals as select Branch, sum(Amount) as total from sales group by Branch');
    await expect(status).toContainText('Made the SQL table totals with 2 rows.');
    await expect(page.locator('#dd-sql-tables .sql-owned', { hasText: 'totals' })).toBeVisible();
    await expect(page.locator('#dd-sql-undo')).toBeEnabled();
  });

  await test.step('change it, read it back, undo', async () => {
    await run("insert into totals values ('Khulna', 7)");
    await expect(status).toContainText('Added 1 row to totals.');
    await run('select count(*) as n from totals');
    await expect(page.locator('#dd-sql-result tbody')).toContainText('3');
    await page.click('#dd-sql-undo');
    await expect(status).toContainText('Undone: Added 1 row to totals.');
    await run('select count(*) as n from totals');
    await expect(page.locator('#dd-sql-result tbody')).toContainText('2');
  });

  await test.step('pasted data stays read-only', async () => {
    await run('delete from sales');
    await expect(status).toHaveClass(/sql-error/);
  });

  await test.step('the change log lists the changes', async () => {
    await page.click('#dd-sql-log');
    await expect(page.locator('#dd-sql-log-table tbody tr')).toHaveCount(3);
    await expect(page.locator('#dd-sql-log-table tbody tr').first()).toContainText('UNDO');
    await page.click('#dd-sql-clear-log');
    await expect(status).toContainText('No changes yet.');
  });

  await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
  await expect(page.locator('#modal-data')).toBeHidden();
  await expect(page.locator('#data-source-list')).toContainText('SQL table (saved in this file)');
});

test('SQL saves views that stay up to date', async ({ page, app }) => {
  await app.workspace('data');
  await pasteData(page, 'Sales', 'Branch,Amount\nDhaka,10\nDhaka,20\nSylhet,5\n');
  await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');
  await page.click('#rtab-data-editors');
  await page.locator('#rpane-data-editors .rb[data-label="SQL Editor"]').click();
  const status = page.locator('#dd-sql-status');
  const run = async (sql) => {
    await page.fill('#dd-sql', sql);
    await page.locator('#dd-sql').press('Control+Enter');
  };

  await test.step('save a view over a SQL table', async () => {
    await run('create table orders as select * from sales');
    await expect(status).toContainText('Made the SQL table orders');
    await run('create view Totals as select Branch, sum(Amount) as total from orders group by Branch');
    await expect(status).toContainText('Saved the SQL view Totals.');
    await expect(page.locator('#dd-sql-tables .sql-view', { hasText: 'totals' })).toBeVisible();
  });

  await test.step('the view shows new rows at once', async () => {
    await run("insert into orders values ('Sylhet', 15)");
    await run("select total from totals where Branch = 'Sylhet'");
    await expect(page.locator('#dd-sql-result tbody')).toContainText('20');
  });

  await test.step('a view has no rows of its own to change', async () => {
    await run('delete from totals');
    await expect(status).toHaveClass(/sql-error/);
    await expect(status).toContainText('CREATE OR REPLACE VIEW');
  });

  await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
  await expect(page.locator('#modal-data')).toBeHidden();
  await expect(page.locator('#data-source-list')).toContainText('SQL view (saved in this file)');
});

// Phase 4b-7: the SQL editor colours the text, suggests names, tidies up,
// marks where an error is, runs a selected part and keeps a history.
test('SQL editor colours, suggests, tidies and remembers', async ({ page, app }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await app.workspace('data');
  await pasteData(page, 'Sales', 'Branch,Amount\nDhaka,10\nDhaka,20\nSylhet,5\n');
  await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');
  await page.click('#rtab-data-editors');
  await page.locator('#rpane-data-editors .rb[data-label="SQL Editor"]').click();
  await expect(page.locator('#dd-sql-tables')).toContainText('sales');
  const sql = page.locator('#dd-sql');
  const status = page.locator('#dd-sql-status');
  const strip = page.locator('#dd-sql-complete');

  await test.step('the dialog fits a 1280 x 720 screen, with the help shown by "?"', async () => {
    const help = page.locator('#dd-sql-help');
    await expect(help).toBeHidden();
    await page.click('#dd-sql-help-btn');
    await expect(help).toBeVisible();
    await expect(help).toContainText('CREATE VIEW');
    const card = await page.locator('#modal-data-card').boundingBox();
    expect(card.y).toBeGreaterThanOrEqual(0);
    expect(card.y + card.height).toBeLessThanOrEqual(720);
    await page.click('#dd-sql-help-btn');
    await expect(help).toBeHidden();
  });

  await test.step('lines are numbered', async () => {
    await sql.fill('select *\nfrom sales\nlimit 1');
    await expect(page.locator('.sql-gutter')).toHaveText(/^\s*1\s+2\s+3\s*$/);
  });

  await test.step('keywords and view names are coloured', async () => {
    await sql.fill('select Branch from sales');
    await expect(page.locator('.sql-hl .sq-kw').first()).toHaveText('select');
    await expect(page.locator('.sql-hl .sq-table')).toHaveText('sales');
  });

  await test.step('view names and columns are suggested', async () => {
    await sql.fill('');
    await sql.pressSequentially('select * from sa');
    await expect(strip.locator('.sql-opt').first()).toHaveText('sales');
    await sql.press('Tab');
    await expect(sql).toHaveValue('select * from sales');
    await sql.fill('select  from sales');
    await sql.evaluate((el) => el.setSelectionRange(7, 7));
    await sql.pressSequentially('Am');
    // Columns are looked up in the background; Ctrl+Space asks again.
    await expect
      .poll(async () => {
        await sql.press('Control+Space');
        return strip.textContent();
      })
      .toContain('Amount');
    await sql.press('Tab');
    await expect(sql).toHaveValue('select Amount from sales');
  });

  await test.step('Escape closes the suggestions, not the dialog', async () => {
    await sql.fill('');
    await sql.pressSequentially('select * from s');
    await expect(strip.locator('.sql-opt').first()).toBeVisible();
    await sql.press('Escape');
    await expect(strip.locator('.sql-opt')).toHaveCount(0);
    await expect(page.locator('#modal-data')).toBeVisible();
  });

  await test.step('a mistake is marked where it is', async () => {
    await sql.fill('select *\nfro sales');
    await sql.press('Control+Enter');
    await expect(status).toHaveClass(/sql-error/);
    await expect(page.locator('.sql-hl .sq-err')).toHaveCount(1);
  });

  await test.step('Tidy up puts clauses on their own lines', async () => {
    await sql.fill('select branch, sum(amount) as t from sales group by branch');
    await page.click('#dd-sql-format');
    const tidy = 'SELECT branch, sum(amount) AS t\nFROM sales\nGROUP BY branch';
    await expect(sql).toHaveValue(tidy);
    await sql.press('Control+z');
    await expect(sql).toHaveValue('select branch, sum(amount) as t from sales group by branch');
    await page.click('#dd-sql-format');
    await expect(sql).toHaveValue(tidy);
    await sql.press('Control+Enter');
    await expect(status).toContainText('2 rows');
  });

  await test.step('only the selected part runs', async () => {
    await sql.fill('select 1 as a;\nselect 2 as b');
    await sql.evaluate((el) => el.setSelectionRange(15, el.value.length));
    await sql.press('Control+Enter');
    await expect(status).toContainText('selected part only');
    await expect(page.locator('#dd-sql-result thead')).toContainText('b');
  });

  await test.step('History puts an earlier statement back', async () => {
    await expect(page.locator('#dd-sql-history')).toHaveText('History (3)');
    await page.click('#dd-sql-history');
    const items = page.locator('#dd-sql-history-list button');
    await expect(items).toHaveCount(3);
    await expect(items.first()).toHaveText('select 2 as b');
    const card = await page.locator('#modal-data-card').boundingBox();
    expect(card.y).toBeGreaterThanOrEqual(0);
    expect(card.y + card.height).toBeLessThanOrEqual(720);
    await items.nth(2).click();
    await expect(sql).toHaveValue('select *\nfro sales');
  });

  await test.step('find and replace, undone in one step', async () => {
    await sql.fill('select Amount, Amount as net_amount\nfrom sales');
    await sql.press('Control+f');
    await page.fill('#dd-find-text', 'amount');
    await expect(page.locator('#dd-find-count')).toContainText('of 3');
    await expect(page.locator('.sql-hl .sq-hit')).toHaveCount(3);
    await page.check('#dd-find-words');
    await expect(page.locator('#dd-find-count')).toContainText('of 2');
    await page.fill('#dd-find-with', 'Branch');
    await page.click('#dd-find-all');
    await expect(sql).toHaveValue('select Branch, Branch as net_amount\nfrom sales');
    await sql.press('Control+z');
    await expect(sql).toHaveValue('select Amount, Amount as net_amount\nfrom sales');
    await sql.press('Escape');
    await expect(page.locator('#dd-find')).toBeHidden();
    await expect(page.locator('#modal-data')).toBeVisible();
  });

  await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
  await expect(page.locator('#modal-data')).toBeHidden();
});

// Phase 4b-7b: the Steps Editor shows every Applied Step as text, saves
// the text back into steps, and refuses a line it cannot read.
test('Steps Editor edits Applied Steps as text', async ({ page, app }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await app.workspace('data');
  await pasteData(page, 'More', 'Branch,Amount\nBarishal,100\n');
  await pasteData(page, 'Sales', 'Branch,Amount\nDhaka,10\nDhaka,20\nSylhet,5\n');
  await page.locator('#data-source-list .table-nav-item', { hasText: 'Sales' }).click();
  await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');
  await page.click('#rtab-data-editors');
  await page.locator('#rpane-data-editors .rb[data-label="Steps Editor"]').click();
  const text = page.locator('#dd-steps-text');
  const status = page.locator('#dd-steps-status');
  await expect(text).toHaveValue('');
  await expect(page.locator('#dd-steps-views')).toContainText('more');

  await test.step('the dialog fits a 1280 x 720 screen, with the help open', async () => {
    await page.locator('#dd-steps-help summary').click();
    const card = await page.locator('#modal-data-card').boundingBox();
    expect(card.y).toBeGreaterThanOrEqual(0);
    expect(card.y + card.height).toBeLessThanOrEqual(720);
    await page.locator('#dd-steps-help summary').click();
  });

  await test.step('step words are coloured and columns suggested', async () => {
    await text.pressSequentially('FILTER Am');
    await expect(page.locator('#dd-sql-complete .sql-opt').first()).toHaveText('Amount');
    // The help was just clicked, so the editor lost focus a moment ago; that
    // late close must not shut the suggestions opened after it came back.
    await page.waitForTimeout(300);
    await expect(page.locator('#dd-sql-complete .sql-opt').first()).toHaveText('Amount');
    await text.press('Tab');
    await expect(text).toHaveValue('FILTER Amount');
    await expect(page.locator('.sql-hl .sq-kw').first()).toHaveText('FILTER');
  });

  await test.step('a line it cannot read is marked and nothing changes', async () => {
    await text.fill("FILTER Amount > 5;\nADD COLUMN x = read_csv('C:/data.csv')");
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Save' }).click();
    await expect(status).toHaveClass(/sql-error/);
    await expect(status).toContainText('Line 2');
    await expect(status).toContainText('Nothing was changed');
    await expect(page.locator('.sql-hl .sq-err')).toHaveCount(1);
    await expect(page.locator('.sql-gutter .sq-err-line')).toHaveText('2');
    await expect(page.locator('#applied-steps-list .step-card')).toHaveCount(1);
  });

  await test.step('a step may run over lines, and Tidy up lays them out', async () => {
    await text.fill('filter Amount>5\n  and Branch = \'Dhaka\' ; limit 9');
    await expect(page.locator('.sql-gutter')).toHaveText(/^\s*1\s+2\s*$/);
    await page.click('#dd-steps-tidy');
    await expect(text).toHaveValue("FILTER Amount > 5 AND Branch = 'Dhaka';\nLIMIT 9;\n");
    await text.fill('FILTER Amount > 5\nLIMIT 9');
    await page.click('#dd-steps-tidy');
    await expect(status).toContainText('Line 2');
    await expect(status).toContainText(';');
  });

  await test.step('saving turns the lines into steps, with -- for a switched-off step', async () => {
    await text.fill('FILTER Amount > 5;\nADD COLUMN Twice =\n  Amount * 2;\n-- SORT BY Amount DESC;\nAPPEND more');
    await text.press('Control+Enter');
    await expect(page.locator('#modal-data')).toBeHidden();
    await expect(page.locator('#applied-steps-list .step-card')).toHaveCount(5);
    await expect(page.locator('#applied-steps-list .step-card.off')).toHaveCount(1);
    await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');
  });

  await test.step('opening it again shows the same text', async () => {
    await page.click('#btn-steps-editor');
    await expect(text).toHaveValue('FILTER Amount > 5;\nADD COLUMN Twice = Amount * 2;\n-- SORT BY Amount DESC;\nAPPEND more;\n');
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
    await expect(page.locator('#modal-data')).toBeHidden();
  });
});

// Phase 4b-7c: each editor can open in a window of its own. The harness has
// no desktop windows, so this checks the page such a window loads, and that
// the main window reloads when the shell tells it data changed.
test('the SQL Editor and the Steps Editor pop out into pages of their own', async ({ page, app, context }) => {
  await app.workspace('data');
  await pasteData(page, 'Sales', 'Branch,Amount\nDhaka,10\nDhaka,20\nSylhet,5\n');
  await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');

  await test.step('outside the desktop app, Pop out says it cannot', async () => {
    await page.click('#rtab-data-editors');
    await page.locator('#rpane-data-editors .rb[data-label="SQL Editor"]').click();
    await page.click('#dd-sql-popout');
    await expect(page.locator('.toast').last()).toContainText('only in the DocuGrid desktop app');
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
  });

  const editorPage = async (kind, pipeline) => {
    const p = await context.newPage();
    const errors = [];
    p.on('pageerror', (e) => errors.push(String(e)));
    await p.addInitScript(([k, id]) => {
      globalThis.__DG_EDITOR__ = Object.freeze({ kind: k, pipeline: id });
    }, [kind, pipeline]);
    await p.goto(`${app.origin}/`);
    return { p, errors };
  };

  await test.step('the SQL Editor page shows the editor alone', async () => {
    const { p, errors } = await editorPage('sql', null);
    await expect(p.locator('#dd-sql')).toBeVisible();
    await expect(p.locator('.app-shell')).toBeHidden();
    await expect(p.locator('#dd-sql-popout')).toHaveCount(0);
    await expect(p.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' })).toHaveCount(0);
    await p.fill('#dd-sql', 'create table totals as select Branch, sum(Amount) as total from sales group by Branch');
    await p.locator('#dd-sql').press('Control+Enter');
    await expect(p.locator('#dd-sql-status')).toContainText('Made the SQL table totals with 2 rows.');
    await page.evaluate(() => globalThis.__dgRefresh());
    await expect(page.locator('#data-source-list')).toContainText('totals');
    expect(errors).toEqual([]);
    await p.close();
  });

  await test.step('the Steps Editor page saves steps of the view it was opened for', async () => {
    const state = await app.ipc({ cmd: 'data_state' });
    const source = state.sources.find((x) => x.display_name === 'Sales');
    const sales = state.pipelines.find((x) => x.input === source.id);
    const { p, errors } = await editorPage('steps', sales.id);
    await expect(p.locator('#modal-data-title')).toContainText('Steps Editor');
    await expect(p.locator('#dd-steps-popout')).toHaveCount(0);
    await p.fill('#dd-steps-text', 'LIMIT 1;');
    await p.locator('#dd-steps-text').press('Control+Enter');
    await expect(p.locator('.toast').last()).toContainText('Applied Steps saved: 1 step.');
    await expect(p.locator('#dd-steps-text')).toBeVisible();
    await page.locator('#data-source-list .table-nav-item', { hasText: 'Sales' }).click();
    await page.evaluate(() => globalThis.__dgRefresh());
    // The list starts with the source's own card, then the saved step.
    await expect(page.locator('#applied-steps-list .step-card')).toHaveCount(2);
    await expect(page.locator('#duckdb-row-header')).toContainText('1 row');
    expect(errors).toEqual([]);
    await p.close();
  });

  await test.step('in the main window, Pop out refuses unsaved step changes', async () => {
    await page.click('#btn-steps-editor');
    await page.fill('#dd-steps-text', 'LIMIT 2;');
    await page.click('#dd-steps-popout');
    await expect(page.locator('#dd-steps-status')).toContainText('Save your changes first');
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
  });
});

// Phase 4b-7c: a file's columns are shown before it is added: keep or leave
// out each one, rename it, change its type, with a few values to go by.
test('the column picker shapes a file before it is added', async ({ page, app }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  const file = path.join(app.scratch, 'branches.csv');
  writeFileSync(file, 'Id,Junk,Amount,Branch\n1,x,10.5,Dhaka\n2,y,20,Sylhet\n3,z,5,Khulna\n');
  await app.workspace('data');
  const row = (name) => page.locator('#dd-pick-list .pick-row', { has: page.locator(`[aria-label="Keep ${name}"]`) });
  const addFile = () => page.locator('#modal-data-card .modal-footer button', { hasText: 'Add file' }).click();

  await test.step('Cancel adds nothing', async () => {
    await app.pick('open', file);
    await page.click('[data-add-source="csv"]');
    await expect(page.locator('#modal-data')).toBeVisible();
    await expect(page.locator('#dd-pick-list .pick-row')).toHaveCount(4);
    await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
    await expect(page.locator('.toast').last()).toContainText('The file was not added.');
    await expect(page.locator('#data-source-list')).not.toContainText('branches');
  });

  await test.step('types, values, Include All and Exclude All', async () => {
    await app.pick('open', file);
    await expect(page.locator('#modal-data')).toBeHidden();
    await page.click('[data-add-source="csv"]');
    await expect(page.locator('#modal-data')).toBeVisible();
    await expect(page.locator('#modal-data-title')).toContainText('branches');
    await expect(row('Id').locator('.pick-type')).toHaveValue('whole');
    await expect(row('Amount').locator('.pick-type')).toHaveValue('number');
    await expect(row('Branch').locator('.pick-type')).toHaveValue('text');
    await expect(row('Branch').locator('.pick-samples')).toContainText(/Dhaka|Sylhet|Khulna/);
    const card = await page.locator('#modal-data-card').boundingBox();
    expect(card.y + card.height).toBeLessThanOrEqual(720);
    await page.click('#dd-pick-none');
    await expect(page.locator('#dd-pick-status')).toContainText('0 of 4 columns kept.');
    await addFile();
    await expect(page.locator('#dd-pick-status')).toContainText('Keep at least one column');
    await page.click('#dd-pick-all');
    await expect(page.locator('#dd-pick-status')).toContainText('4 of 4 columns kept.');
  });

  await test.step('the choices become the first Applied Steps', async () => {
    await row('Junk').locator('.pick-keep').uncheck();
    await row('Id').locator('.pick-rename-btn').click();
    await row('Id').locator('.pick-rename').fill('Code');
    await row('Amount').locator('.pick-type').selectOption('whole');
    await addFile();
    await expect(page.locator('#modal-data')).toBeHidden();
    await expect(page.locator('#applied-steps-list .step-card')).toHaveCount(4);
    await expect(page.locator('#duckdb-grid-container thead')).toContainText('Code');
    await expect(page.locator('#duckdb-grid-container thead')).not.toContainText('Junk');
    await expect(page.locator('#duckdb-row-header')).toContainText('3 rows');
  });
});

// Phase 4b-7d: relationships, like Power BI's model view. Two tables are
// linked once; pivots and the Related columns step then read the other
// table's columns with no Merge step.
test('relationships link two tables once, for pivots and the Related step', async ({ page, app }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await app.workspace('data');
  await pasteData(page, 'Customers', 'Id,Region\nc1,North\nc2,South\n');
  await pasteData(page, 'Sales', 'Cust,Amount\nc1,10\nc2,20\nc1,5\nc9,1\n');
  const footer = (text) => page.locator('#modal-data-card .modal-footer button', { hasText: text });
  const field = (label) => page.locator(`#pb-fields button[aria-label="${label}"]`);
  const openLinks = async () => {
    await page.click('#rtab-data-combine');
    await page.click('#rpane-data-combine .rb[data-label="Relationships"]');
    await expect(page.locator('#modal-data')).toBeVisible();
    await expect(page.locator('#modal-data-title')).toHaveText('Relationships');
  };

  await test.step('link Sales to Customers after checking the match', async () => {
    await openLinks();
    await expect(page.locator('#dd-rel-list')).toContainText('No links yet');
    await page.selectOption('#dd-rel-many', { label: 'Sales' });
    await page.selectOption('#dd-rel-one', { label: 'Customers' });
    await expect(page.locator('#dd-rel-one-col option[value="Id"]')).toHaveCount(1);
    await expect(page.locator('#dd-rel-many-col option[value="Cust"]')).toHaveCount(1);
    await page.selectOption('#dd-rel-many-col', 'Cust');
    await page.selectOption('#dd-rel-one-col', 'Id');
    await page.click('#dd-rel-check');
    await expect(page.locator('#dd-rel-status')).toHaveText(
      '3 of 4 rows of Sales find a match in Customers. Each value of Id appears once in Customers.',
    );
    await footer('Add link').click();
    await expect(page.locator('#dd-rel-list .rel-row')).toHaveCount(1);
    await expect(page.locator('#dd-rel-list')).toContainText('Sales.Cust → Customers.Id');
    await expect(page.locator('#dd-rel-list')).toContainText('One to many');
    // The dialog fits a 720p screen.
    const box = await page.locator('#modal-data-card').boundingBox();
    expect(box.y + box.height).toBeLessThanOrEqual(720);
    await footer('Cancel').click();
    await expect(page.locator('#modal-data')).toBeHidden();
  });
  const state = await app.ipc({ cmd: 'data_state' });
  expect(state.relationships).toHaveLength(1);
  expect(state.relationships[0].many_column).toBe('Cust');

  await test.step('a pivot on Sales lists the Customers fields, with no Merge step', async () => {
    await page.locator('#data-source-list .table-nav-item', { hasText: 'Sales' }).click();
    await page.click('#btn-pivot-builder');
    await expect(page.locator('#modal-data')).toBeVisible();
    await expect(page.locator('#pb-fields .pb-group')).toHaveText('From Customers (linked)');
    await field('Add Region to Rows').click();
    await field('Add Amount to Values').click();
    await page.fill('#pb-name', 'Sales by region');
    await footer('Create pivot table').click();
    await expect(page.locator('#modal-data')).toBeHidden();
    const grid = page.locator('#duckdb-grid-container');
    await expect(grid.locator('tbody tr', { hasText: 'North' })).toContainText('15');
    await expect(grid.locator('tbody tr', { hasText: 'South' })).toContainText('20');
    await expect(page.locator('#applied-steps-list')).toContainText('Related columns');
    await expect(page.locator('#applied-steps-list')).not.toContainText('Merge');
    // Edit pivot opens it again with the linked field in Rows.
    await page.click('#btn-edit-pivot');
    await expect(page.locator('#pb-rows')).toContainText('Region');
    await footer('Cancel').click();
  });

  await test.step('the Related columns step brings a linked column into a table', async () => {
    await page.locator('#data-source-list .table-nav-item', { hasText: 'Sales' }).filter({ hasNotText: 'by region' }).click();
    await expect(page.locator('#duckdb-grid-container')).toContainText('c9');
    await page.selectOption('#step-add', 'related');
    await expect(page.locator('#sf-rel-cols option')).toHaveText(['Region']);
    await page.click('#step-form-add');
    await expect(page.locator('#applied-steps-list')).toContainText('Related columns');
    await expect(page.locator('#applied-steps-list')).toContainText('Region from Customers');
    await expect(page.locator('#duckdb-grid-container')).toContainText('South');
  });

  await test.step('a pivot on Customers adds up the sales of each first', async () => {
    await page.locator('#data-source-list .table-nav-item', { hasText: 'Customers' }).click();
    await page.click('#btn-pivot-builder');
    await expect(page.locator('#pb-fields .pb-group')).toHaveText('From Sales (linked, summed up first)');
    await expect(field('Add Amount to Rows')).toHaveCount(0);
    await field('Add Region to Rows').click();
    await field('Add Amount to Values').click();
    await expect(page.locator('#pb-values select[aria-label="Summary for Amount"] option')).toHaveText(['Sum', 'Count', 'Min', 'Max']);
    await page.fill('#pb-name', 'Regions');
    await footer('Create pivot table').click();
    await expect(page.locator('#modal-data')).toBeHidden();
    await expect(page.locator('#duckdb-grid-container tbody tr', { hasText: 'North' })).toContainText('15');
    await expect(page.locator('.toast', { hasText: '1 row of Sales matches no row of Customers' })).toHaveCount(1);
  });

  await test.step('the chart dialog lists linked columns and makes a view for them', async () => {
    const views = (await app.ipc({ cmd: 'data_state' })).pipelines;
    const customers = views[0].id;
    await page.locator('#data-source-list .table-nav-item', { hasText: 'Customers' }).click();
    await page.click('#btn-chart-from-data');
    await expect(page.locator('#cc-source')).toHaveValue(`view:${customers}`);
    await page.selectOption('#cc-category', 'Region');
    await page.locator('.cc-value[value="Amount"]').check();
    await page.locator('.cc-value[value="Region"]').uncheck();
    await expect(page.locator('#cc-live-preview img')).toBeVisible();
    await page.click('#cc-submit-btn');
    await expect(page.locator('.toast', { hasText: 'Customers with Amount' })).toHaveCount(1);
    expect((await app.ipc({ cmd: 'data_state' })).pipelines).toHaveLength(views.length + 1);
    await app.workspace('data');
  });

  await test.step('a link in use stays until the steps that read it go', async () => {
    await openLinks();
    await expect(page.locator('#dd-rel-list')).toContainText('Sales by region');
    await page.locator('#dd-rel-list button[aria-label^="Remove the link"]').click();
    await expect(page.locator('.toast').last()).toContainText('reads columns through the link between Sales and Customers');
    await expect(page.locator('#dd-rel-list .rel-row')).toHaveCount(1);
    await footer('Cancel').click();
  });
});
