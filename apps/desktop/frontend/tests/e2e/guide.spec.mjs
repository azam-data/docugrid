// The user guide's pictures (docs/guide/img), taken from the real app by
// doing the steps the guide describes. Each run writes them to
// test-results/guide-shots; CI keeps them as the "guide-screenshots"
// artifact. When the UI changes, copy the new ones into docs/guide/img.
//
// Because the steps are the guide's own, this also checks that they still
// work: a renamed button or a changed shortcut fails here.
import path from 'node:path';
import { mkdirSync } from 'node:fs';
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
  await shot(page, 'preview');
});
