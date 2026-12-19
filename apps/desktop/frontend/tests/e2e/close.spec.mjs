// Release 0.0.1: closing the window with unsaved changes asks first. The
// desktop shell runs __dgAskClose when the window is closed while the
// report has unsaved changes; here the test runs it the same way.
import { test, expect } from './fixtures.mjs';

test('closing with unsaved changes asks, and Cancel keeps the window', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await page.locator('#editor .doc-block').first().click();
  await page.keyboard.type('Unsaved words');
  // Not awaited: the question waits for the person's answer.
  await page.evaluate(() => {
    globalThis.__dgAskClose();
  });
  await expect(page.locator('#modal-confirm')).toBeVisible();
  await expect(page.locator('#confirm-text')).toHaveText('Close DocuGrid? Unsaved changes in this report will be lost.');
  await page.click('#confirm-cancel');
  await expect(page.locator('#modal-confirm')).toBeHidden();
  await expect(page.locator('#editor')).toContainText('Unsaved words');

  // Asked twice at once, it shows one question.
  await page.evaluate(() => {
    globalThis.__dgAskClose();
    globalThis.__dgAskClose();
  });
  await expect(page.locator('#modal-confirm')).toBeVisible();
  // Agreeing sends close_window; outside the desktop shell the core refuses
  // it, and the page stays as it is.
  await page.click('#confirm-ok');
  await expect(page.locator('#modal-confirm')).toBeHidden();
  const r = await app.ipc({ cmd: 'close_window' });
  expect(r.kind).toBe('error');
});
