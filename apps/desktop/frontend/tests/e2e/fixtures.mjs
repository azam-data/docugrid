// Each test gets its own app core (a fresh docugrid-harness process) and a
// scratch folder, so tests never see each other's documents or data.
import { test as base, expect } from '@playwright/test';
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '../../../../..');
const harnessExe =
  process.env.DOCUGRID_HARNESS || path.join(repo, 'target', 'debug', process.platform === 'win32' ? 'docugrid-harness.exe' : 'docugrid-harness');
const uiDir = path.resolve(here, '../../../ui');

function startHarness(env = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(harnessExe, [uiDir, '0'], { stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, ...env } });
    let out = '';
    const fail = (why) => reject(new Error(`harness did not start: ${why}\n${out}`));
    child.on('error', (e) => fail(e.message));
    child.on('exit', (code) => fail(`exited with ${code}`));
    child.stderr.on('data', (d) => process.stderr.write(d));
    child.stdout.on('data', (d) => {
      out += d.toString();
      const m = out.match(/LISTENING (\d+)/);
      if (m) {
        child.removeAllListeners('exit');
        resolve({ child, origin: `http://127.0.0.1:${m[1]}` });
      }
    });
  });
}

export const test = base.extend({
  // A scratch folder for files the "dialogs" pick.
  // eslint-disable-next-line no-empty-pattern
  scratch: async ({}, use) => {
    const dir = mkdtempSync(path.join(tmpdir(), 'dgd-e2e-'));
    await use(dir);
    rmSync(dir, { recursive: true, force: true });
  },

  // The editor a test starts in. The window opens on the pages (Phase 7);
  // most tests type, so they switch to the classic editor first.
  startEditor: ['classic', { option: true }],

  // Whether sign-back reviews are kept, in the scratch folder.
  keepReviews: [false, { option: true }],

  app: async ({ page, scratch, startEditor, keepReviews }, use) => {
    const { child, origin } = await startHarness(keepReviews ? { DOCUGRID_REVIEWS_DIR: path.join(scratch, 'reviews') } : {});
    const outside = [];
    const ipcBodies = [];
    const pageErrors = [];
    page.on('request', (req) => {
      const url = req.url();
      if (!url.startsWith(`${origin}/`) && !url.startsWith('blob:') && !url.startsWith('data:')) outside.push(url);
    });
    page.on('response', async (res) => {
      if (res.url() === `${origin}/ipc`) {
        try {
          ipcBodies.push(await res.text());
        } catch {
          /* page closed */
        }
      }
    });
    page.on('pageerror', (e) => pageErrors.push(String(e)));

    const app = {
      origin,
      scratch,
      ipcBodies,
      /** Queues the file the next open/save dialog will "pick". */
      async pick(kind, file) {
        const r = await page.request.post(`${origin}/__test/dialog`, { data: { kind, path: file } });
        expect(r.ok()).toBeTruthy();
      },
      async host() {
        return (await page.request.get(`${origin}/__test/host`)).json();
      },
      /** Calls the app core directly (as the UI would). */
      async ipc(request) {
        const r = await page.request.post(`${origin}/ipc`, { headers: { 'content-type': 'text/plain' }, data: JSON.stringify(request) });
        return r.json();
      },
      async workspace(name) {
        await page.click(`#rail-${name}`);
        await expect(page.locator(`#view-${name}`)).toBeVisible();
      },
    };

    await page.goto(`${origin}/`);
    await expect(page.locator('#page-editor')).toBeVisible();
    if (startEditor === 'classic') {
      await page.evaluate(() => document.getElementById('btn-view-classic').click());
      await expect(page.locator('#editor .doc-section')).toBeVisible();
    }
    await use(app);

    // Every test: nothing left the machine, no page errors, and no
    // answer from the app core carried a raw file path.
    expect(outside, 'requests outside the app').toEqual([]);
    expect(pageErrors, 'uncaught page errors').toEqual([]);
    for (const body of ipcBodies) expect(body.includes(scratch), `raw path in an answer: ${body.slice(0, 200)}`).toBe(false);
    child.kill();
  },
});

export { expect };

/** The document as the app core holds it. */
export async function coreDocument(app) {
  const r = await app.ipc({ cmd: 'document' });
  expect(r.kind).toBe('document');
  return r.document;
}

/** Puts `blocks` in front of the report through the app core, as one edit,
 * and has the window read the document again; pages on show are laid out
 * with them. */
export async function fillReport(app, page, blocks) {
  const picture = page.locator('#live-pages .live-page-img').first();
  const onPages = await page.locator('#page-editor').isVisible();
  if (onPages) await expect(picture).toHaveAttribute('src', /^blob:/, { timeout: 30_000 });
  const before = onPages && (await picture.getAttribute('src'));
  const section = (await coreDocument(app)).sections[0].id;
  const commands = blocks.map((block, index) => ({ op: 'insert_block', section, index, block }));
  expect((await app.ipc({ cmd: 'edit', label: 'Fill', commands })).kind).toBe('edited');
  await page.evaluate(() => {
    document.getElementById('btn-redo').disabled = false;
  });
  await page.click('#btn-redo');
  if (onPages) await expect(picture).not.toHaveAttribute('src', before, { timeout: 30_000 });
}

/** All plain text in the core's document, block by block. */
export function blockTexts(doc) {
  const out = [];
  for (const s of doc.sections) {
    for (const b of s.blocks) {
      const c = b.content;
      if (c.inlines) out.push(c.inlines.filter((i) => i.type === 'text').map((i) => i.text).join(''));
    }
  }
  return out;
}

/** Waits until the editor's edits have reached the app core. */
export async function synced(page) {
  await page.waitForTimeout(300);
  await page.evaluate(() => new Promise((r) => setTimeout(r, 0)));
}
