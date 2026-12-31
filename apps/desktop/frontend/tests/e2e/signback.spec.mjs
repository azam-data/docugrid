// Phase 5 part 2b: the Smart Sign-Back Review Studio on the Publish
// workspace. The sample PDF and scans come from the signback_sample
// example (cargo build -p signback-core --example signback_sample).
import { test, expect } from './fixtures.mjs';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '../../../../..');
const sampleExe =
  process.env.SIGNBACK_SAMPLE ||
  path.join(repo, 'target', 'debug', 'examples', process.platform === 'win32' ? 'signback_sample.exe' : 'signback_sample');

test.use({ keepReviews: true });

test('Review Studio lines up scans, warns, cleans up and saves a checked copy', async ({ page, app }) => {
  test.skip(!existsSync(sampleExe), 'signback_sample example not built');
  execFileSync(sampleExe, [app.scratch]);
  const file = (name) => path.join(app.scratch, name);

  await app.workspace('publish');
  await page.click('#subtab-signback');
  await expect(page.locator('#publish-tab-signback')).toBeVisible();
  await expect(page.locator('#sb-add-scan')).toBeDisabled();

  // Step 1: the exported PDF and two scans.
  await app.pick('open', file('signback-sample.pdf'));
  await page.click('#sb-open-pdf');
  await expect(page.locator('#sb-pdf')).toContainText('signback-sample.pdf');
  await expect(page.locator('#sb-add-scan')).toBeEnabled();

  await app.pick('open', file('signback-scan-p1-signed.png'));
  await page.click('#sb-add-scan');
  await expect(page.locator('#sb-scans .sb-scan')).toHaveCount(1, { timeout: 60_000 });
  await expect(page.locator('#sb-scans .sb-scan').first()).toContainText('Page 1');
  await expect(page.locator('#sb-scans .sb-scan').first()).toContainText('no warnings');
  await expect(page.locator('#sb-canvas img.sb-ink')).toBeVisible();

  await app.pick('open', file('signback-scan-p2-upside-down.png'));
  await page.click('#sb-add-scan');
  await expect(page.locator('#sb-scans .sb-scan')).toHaveCount(2, { timeout: 60_000 });
  await expect(page.locator('#sb-scans .sb-scan').nth(1)).toContainText('upside down');

  // Step 2: brush across the ink, then take it back.
  await page.check('#sb-brush');
  const sheet = page.locator('#sb-sheet');
  const inkbox = page.locator('#sb-canvas .sb-inkbox');
  await inkbox.scrollIntoViewIfNeeded();
  const box = await inkbox.boundingBox();
  await page.mouse.move(box.x + box.width * 0.3, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.7, box.y + box.height / 2, { steps: 5 });
  await page.mouse.up();
  await expect(page.locator('#sb-undo')).toBeEnabled();
  await page.click('#sb-undo');
  await expect(page.locator('#sb-undo')).toBeDisabled();
  await expect(sheet).toBeVisible();

  // The review stays when another PDF is opened, or after a restart.
  await expect(page.locator('#sb-kept')).toContainText('Kept on this PC');
  const other = file('other.pdf');
  writeFileSync(other, Buffer.concat([readFileSync(file('signback-sample.pdf')), Buffer.from('\n% another\n')]));
  await app.pick('open', other);
  await page.click('#sb-open-pdf');
  await expect(page.locator('#sb-pdf')).toContainText('other.pdf');
  await expect(page.locator('#sb-scans .sb-scan')).toHaveCount(0);
  await expect(page.locator('#sb-reviews .recovery-row')).toContainText('2 scans');
  await page.click('#sb-reviews .recovery-row button >> text=Go on');
  await expect(page.locator('#sb-scans .sb-scan')).toHaveCount(2);
  await expect(page.locator('#sb-canvas img.sb-ink')).toBeVisible();
  await expect(page.locator('#sb-reviews .recovery-row')).toHaveCount(0);

  // Step 3: save, with the size comparison and the SHA-256 record.
  const signed = file('signback-signed.pdf');
  await app.pick('save', signed);
  await page.click('#sb-save');
  await expect(page.locator('#sb-result')).toContainText('Saved signback-signed.pdf', { timeout: 60_000 });
  await expect(page.locator('#sb-record')).toContainText('SHA-256');
  expect(readFileSync(signed).subarray(0, 5).toString()).toBe('%PDF-');

  await app.pick('open', signed);
  await page.click('#sb-verify');
  await expect(page.locator('#sb-result')).toContainText('the sign-back record checks out');

  // A tampered scan of page 1: remove the first scan, add it, and saving
  // needs the warnings ticked.
  await page.click('#sb-scans .sb-scan >> nth=0 >> button');
  await expect(page.locator('#sb-scans .sb-scan')).toHaveCount(1);
  await app.pick('open', file('signback-scan-p1-tampered.png'));
  await page.click('#sb-add-scan');
  await expect(page.locator('#sb-scans .sb-scan')).toHaveCount(2, { timeout: 60_000 });
  await expect(page.locator('#sb-scans')).toContainText('warning');
  await expect(page.locator('#sb-findings .sb-finding.tamper').first()).toBeVisible();
  await expect(page.locator('#sb-save')).toBeDisabled();
  await page.check('#sb-accept');
  await expect(page.locator('#sb-save')).toBeEnabled();

  // The next round: the signed PDF, and another copy of page 1 that somebody
  // else signed.
  await app.pick('save', file('round-1.pdf'));
  await page.click('#sb-save');
  await page.click('#sb-next-round', { timeout: 60_000 });
  await expect(page.locator('#sb-round')).toContainText('Round 2: pages 1, 2 signed before');
  await expect(page.locator('#sb-scans .sb-scan')).toHaveCount(0);
  await app.pick('open', file('signback-scan-p1-second-signer.png'));
  await page.click('#sb-add-scan');
  await expect(page.locator('#sb-scans .sb-scan')).toHaveCount(1, { timeout: 60_000 });
  await expect(page.locator('#sb-findings')).toContainText('printed before the last signatures');
  await app.pick('save', file('round-2.pdf'));
  await page.click('#sb-save');
  await expect(page.locator('#sb-record')).toContainText('Round 2, page 1', { timeout: 60_000 });
});

test('A PDF of another program: which page, and the weaker check is ticked', async ({ page, app }) => {
  test.skip(!existsSync(sampleExe), 'signback_sample example not built');
  execFileSync(sampleExe, [app.scratch]);
  const file = (name) => path.join(app.scratch, name);
  await app.workspace('publish');
  await page.click('#subtab-signback');
  await app.pick('open', file('other-program.pdf'));
  await page.click('#sb-open-pdf');
  await expect(page.locator('#sb-pdf')).toContainText('other-program.pdf');

  // The PDF has the same empty form twice.
  await app.pick('open', file('other-program-scan.png'));
  await page.click('#sb-add-scan');
  await expect(page.locator('#sb-busy')).toContainText('more than one page', { timeout: 60_000 });
  await expect(page.locator('#sb-offers button')).toHaveText(['Page 3', 'Page 4']);
  await page.click('#sb-offers button >> text=Page 4');
  const scan = page.locator('#sb-scans .sb-scan');
  await expect(scan).toHaveCount(1, { timeout: 60_000 });
  await expect(scan).toContainText('Page 4');
  await expect(scan).toContainText('lined up by its print');
  await expect(scan).toContainText('weaker check');
  await expect(page.locator('#sb-offers button')).toHaveCount(0);

  await expect(page.locator('#sb-save')).toBeDisabled();
  await page.check('#sb-weaker');
  await app.pick('save', file('other-signed.pdf'));
  await page.click('#sb-save');
  await expect(page.locator('#sb-record')).toContainText('lined up by its print (a weaker check)', { timeout: 60_000 });
});
