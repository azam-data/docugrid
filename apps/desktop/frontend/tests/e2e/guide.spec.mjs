// The user guide's pictures (docs/guide/img), taken from the real app by
// doing the steps the guide describes. Each run writes them to
// test-results/guide-shots; CI keeps them as the "guide-screenshots"
// artifact. When the UI changes, copy the new ones into docs/guide/img.
//
// Because the steps are the guide's own, this also checks that they still
// work: a renamed button or a changed shortcut fails here.
import path from 'node:path';
import { existsSync, mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const outDir = path.resolve(here, '../../test-results/guide-shots');
mkdirSync(outDir, { recursive: true });

test.use({ viewport: { width: 1280, height: 800 } });

/** A JPEG of the window, of one element, or of the top of one element. */
async function shot(page, name, target = null, maxHeight = 0) {
  const file = path.join(outDir, `${name}.jpg`);
  await page.mouse.move(0, 0); // no hover tooltips in the picture
  await page.waitForTimeout(400);
  if (!target) {
    await page.screenshot({ path: file, type: 'jpeg', quality: 78 });
    return;
  }
  const box = await page.locator(target).boundingBox();
  expect(box, `${target} is on screen`).toBeTruthy();
  const clip = { x: box.x, y: box.y, width: box.width, height: maxHeight ? Math.min(box.height, maxHeight) : box.height };
  await page.screenshot({ path: file, type: 'jpeg', quality: 80, clip });
}

/** The guide's first report: title, paragraph, heading, paragraph, list. */
async function writeFirstReport(page, app) {
  await page.fill('#paper-title', 'Monthly Treasury Review');
  await page.click('#editor .doc-block');
  await page.keyboard.type('Liquidity stayed strong this month, with both ratios well above the limits.');
  await page.keyboard.press('Enter');
  await page.keyboard.type('# Deposits');
  await page.keyboard.press('Enter');
  await page.keyboard.type('Total deposits grew for the third month in a row.');
  await page.keyboard.press('Enter');
  await page.keyboard.type('- Current accounts rose');
  await page.keyboard.press('Enter');
  await page.keyboard.type('Term deposits held steady');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Enter'); // an empty item ends the list
  await page.keyboard.type('The next review is due at the end of the quarter.');
  await expect.poll(async () => blockTexts(await coreDocument(app))).toContain('The next review is due at the end of the quarter.');
  const doc = await coreDocument(app);
  const kinds = doc.sections[0].blocks.map((b) => b.content.type);
  expect(kinds).toEqual(['paragraph', 'heading', 'paragraph', 'list', 'paragraph']);
}

test('start here: the screen, the first report, saving and the PDF', async ({ page, app }) => {
  await writeFirstReport(page, app);
  await shot(page, 'first-report', '#paper-editor', 430);
  await shot(page, 'screen-overview');

  // Save: Ctrl+S asks for a name the first time.
  const report = path.join(app.scratch, 'Monthly Treasury Review.dgd');
  await expect(page.locator('#doc-file-name')).toContainText('●');
  await app.pick('save', report);
  await page.keyboard.press('Control+s');
  await expect(page.locator('#doc-file-name')).toHaveText('Monthly Treasury Review.dgd');
  await shot(page, 'files-topbar', '.topbar');

  // Quick Export PDF opens Publish and saves the PDF.
  await app.pick('save', path.join(app.scratch, 'Monthly Treasury Review.pdf'));
  await page.click('#btn-quick-export');
  await expect(page.locator('#view-publish')).toBeVisible();
  await expect(page.locator('#export-status')).toContainText('Saved Monthly Treasury Review.pdf', { timeout: 60_000 });
  await expect(page.locator('#pdf-preview-canvas img').first()).toBeVisible();
  await expect(page.locator('#publish-problems')).toContainText('Every value, table, chart and picture resolves.');
  await shot(page, 'publish');
});

test('protect: a generated passphrase is strong enough', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await page.click('#lock-label');
  await page.click('#security-protect');
  await page.click('#pq-generate');
  await expect(page.locator('#entropy-msg')).toContainText('Strong enough');
  await expect(page.locator('#btn-apply-pq')).toBeEnabled();
  await shot(page, 'protect', '#modal-protect .modal-card');
  await page.click('#pq-cancel');
});

test('writing: the ribbon, languages, the outline and the preview', async ({ page, app }) => {
  await page.click('#rtab-document-home');
  await shot(page, 'home-ribbon', '#ribbon');
  await page.click('#rtab-document-insert');
  await shot(page, 'insert-ribbon', '#ribbon');

  await page.fill('#paper-title', 'Three languages');
  await page.click('#editor .doc-block');
  await page.keyboard.type('Liquidity stayed strong this quarter.');
  await page.keyboard.press('Enter');
  await page.keyboard.insertText('ব্যাংকের তারল্য অবস্থান শক্তিশালী ছিল।');
  await page.keyboard.press('Enter');
  // As the guide says: click ⇄ on the Home tab until it says RTL
  // (automatic, LTR, RTL), then type the Arabic paragraph.
  await page.click('#rtab-document-home');
  await page.click('#fmt-dir');
  await page.click('#fmt-dir');
  await expect(page.locator('#toast-container')).toContainText('Text direction: RTL');
  await page.locator('#editor .doc-section .doc-block').nth(2).click();
  await page.keyboard.insertText('ظلت السيولة قوية هذا الربع.');
  await expect
    .poll(async () => blockTexts(await coreDocument(app)))
    .toEqual(['Liquidity stayed strong this quarter.', 'ব্যাংকের তারল্য অবস্থান শক্তিশালী ছিল।', 'ظلت السيولة قوية هذا الربع.']);
  await shot(page, 'languages', '#paper-editor', 340);

  // An equation, as the guide's example.
  await page.keyboard.press('Enter');
  await page.click('#rtab-document-insert');
  await page.click('#ins-eq');
  await page.fill('#math-latex', '\\frac{a}{b} \\times 100');
  await expect(page.locator('#math-status')).toHaveText('Looks good.');
  await page.click('#math-insert');

  // A second section, with a heading, for the outline.
  await page.click('#btn-add-section');
  await page.keyboard.type('# Annex');
  await page.keyboard.press('Enter');
  await page.keyboard.type('Deposit tables follow.');
  await page.fill('#section-title', 'Annex');
  await page.keyboard.press('Tab');
  await expect.poll(async () => (await coreDocument(app)).sections.length).toBe(2);
  await expect(page.locator('#doc-outline')).toBeVisible();
  // The page from its top, so the picture shows the outline beside the text.
  await page.locator('#view-document .editor-scroll').evaluate((el) => (el.scrollTop = 0));
  await shot(page, 'outline', '#view-document .panes-row', 520);

  await page.keyboard.press('Control+p');
  await expect(page.locator('#typst-pane')).toBeVisible();
  await expect(page.locator('#typst-preview-content img').first()).toBeVisible({ timeout: 60_000 });
  // The pane narrows the editor: the page keeps its width and the editor
  // scrolls sideways, so from the left edge the whole left of the page shows.
  await page.locator('#view-document .editor-scroll').evaluate((el) => (el.scrollLeft = 0));
  const scroller = await page.locator('#view-document .editor-scroll').boundingBox();
  const sheet = await page.locator('#editor .doc-section').first().boundingBox();
  expect(sheet.x).toBeGreaterThanOrEqual(scroller.x);
  await expect(page.locator('#toast-container .toast')).toHaveCount(0, { timeout: 10_000 });
  await shot(page, 'preview');
});

// Part 6-5b: data, Calc, live values, tables in the report and charts.
const SALES = 'Branch,Month,Amount\nDhaka,Jan,120\nDhaka,Feb,130\nChittagong,Jan,80\nChittagong,Feb,85\nSylhet,Jan,45\nSylhet,Feb,50\n';
const calcCell = (page, row, col) => page.locator(`#calc-grid-container td[data-row="${row}"][data-col="${col}"]`);

test('numbers: data, steps, a pivot, Calc, a live value, a table and a chart', async ({ page, app }) => {
  // Bring in data: + Paste.
  await app.workspace('data');
  await page.click('#btn-paste-data');
  await page.fill('#paste-name', 'Deposits');
  await page.fill('#paste-text', SALES);
  await page.click('#paste-ok');
  await expect(page.locator('#duckdb-row-header')).toContainText('6 rows');
  await shot(page, 'data');

  // A step: sort by Amount, largest first.
  await page.selectOption('#step-add', 'sort');
  await page.selectOption('#sf-col', 'Amount');
  await page.check('#sf-desc');
  await page.click('#step-form-add');
  await expect(page.locator('#duckdb-grid-container tbody tr').first()).toContainText('130');
  await shot(page, 'data-steps', '#view-data .panes-row', 520);

  // The pivot table builder: Branch in Rows, Month in Columns, Amount in Values.
  await page.click('#btn-pivot-builder');
  const field = (label) => page.locator(`#pb-fields button[aria-label="${label}"]`);
  await field('Add Branch to Rows').click();
  await field('Add Month to Columns').click();
  await field('Add Amount to Values').click();
  await shot(page, 'pivot', '#modal-data-card');
  await page.locator('#modal-data-card .modal-footer button', { hasText: 'Cancel' }).click();
  await expect(page.locator('#modal-data')).toBeHidden();

  // Send to Calc Table.
  await page.click('#btn-send-to-calc');
  await page.fill('#prompt-input', 'Deposits');
  await page.click('#prompt-ok');
  await expect(page.locator('#toast-container')).toContainText('Sent 6 rows to Calc table Deposits');

  // Calc: a formula over the table, and a name for its cell.
  await app.workspace('calc');
  await page.locator('#nav-shown-tables .table-nav-item', { hasText: 'Deposits' }).first().click();
  await expect(page.locator('#calc-grid-container')).toContainText('Sylhet');
  await calcCell(page, 2, 5).click();
  await page.keyboard.type('=SUM(Deposits[Amount])');
  await page.keyboard.press('Enter');
  await expect(calcCell(page, 2, 5)).toHaveText(/510/);
  await calcCell(page, 2, 5).click();
  await page.fill('#calc-cell-ref', 'TotalDeposits');
  await page.press('#calc-cell-ref', 'Enter');
  await expect(page.locator('#nav-names')).toContainText('TotalDeposits');
  await calcCell(page, 3, 1).click();
  await shot(page, 'calc');

  // Insert this table in the report.
  await page.getByRole('button', { name: 'Insert this table in the report' }).click();
  await expect(page.locator('#editor .embed-table')).toContainText('Chittagong');
  await shot(page, 'doc-table', '#editor .embed-frame', 300);

  // A live value: = and the name.
  // The report's first line, above the table.
  await page.locator('#editor .doc-section .doc-block').first().click();
  await page.keyboard.type('Total deposits were ');
  await page.keyboard.type('=');
  await expect(page.locator('#popover-value')).toBeVisible();
  await page.fill('#val-ref', 'TotalDeposits');
  await expect(page.locator('#val-result')).toContainText('Value now: 510');
  await shot(page, 'live-value', '#popover-value');
  await page.click('#val-insert');
  await expect(page.locator('#editor .data-pill')).toContainText('510');

  // A chart from the selected columns.
  await app.workspace('calc');
  await calcCell(page, 2, 1).click();
  await calcCell(page, 7, 3).click({ modifiers: ['Shift'] });
  await page.click('#btn-chart-from-selection');
  await expect(page.locator('#chart-creator-drawer')).toBeVisible();
  await page.fill('#cc-title', 'Deposits by branch');
  // Month holds words, not numbers, so it is not a value to draw.
  await page.locator('.cc-value[value="Month"]').uncheck();
  await expect(page.locator('#cc-live-preview img')).toBeVisible();
  await shot(page, 'chart-maker', '#chart-creator-drawer');
  await page.click('#cc-submit-btn');
  await expect(page.locator('#editor img[data-chart]')).toBeVisible();
});

// Part 6-5c: the Sign-Back Studio, with the sample PDF and a signed scan
// (cargo build -p signback-core --example signback_sample).
const repo = path.resolve(here, '../../../../..');
const sampleExe =
  process.env.SIGNBACK_SAMPLE ||
  path.join(repo, 'target', 'debug', 'examples', process.platform === 'win32' ? 'signback_sample.exe' : 'signback_sample');

test('sign-back: open the PDF, add a signed scan, look at the ink', async ({ page, app }) => {
  test.skip(!existsSync(sampleExe), 'signback_sample example not built');
  execFileSync(sampleExe, [app.scratch]);
  await app.workspace('publish');
  await page.click('#subtab-signback');
  await app.pick('open', path.join(app.scratch, 'signback-sample.pdf'));
  await page.click('#sb-open-pdf');
  await expect(page.locator('#sb-add-scan')).toBeEnabled();
  await app.pick('open', path.join(app.scratch, 'signback-scan-p1-signed.png'));
  await page.click('#sb-add-scan');
  await expect(page.locator('#sb-scans .sb-scan')).toHaveCount(1, { timeout: 60_000 });
  await expect(page.locator('#sb-scans .sb-scan').first()).toContainText('no warnings');
  await expect(page.locator('#sb-canvas img.sb-ink')).toBeVisible();
  await shot(page, 'sign-back');
});
