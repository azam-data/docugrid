// Phase 4 exit gate: pasted content is stripped of scripts and tracking
// pixels, nothing is fetched, and links only open through the app core.
import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

const HOSTILE = `
<meta http-equiv="refresh" content="0;url=https://evil.example/">
<style>body{background:url(https://evil.example/bg.png)}</style>
<p style="background-image:url(https://evil.example/style.png)" onclick="window.__xss=1">Quarterly <b>results</b>
<img src="https://tracker.example/pixel.gif" width="1" height="1" onerror="window.__xss=2">
<img src="data:image/gif;base64,R0lGODlhAQABAAAAACw=">
<a href="javascript:window.__xss=3">unsafe link</a> and
<a href="https://www.bb.org.bd/">safe link</a></p>
<script>window.__xss=4</script>
<iframe src="https://evil.example/frame"></iframe>
<svg onload="window.__xss=5"><image href="https://evil.example/svg.png"/></svg>
<object data="https://evil.example/o.swf"></object>
<form action="https://evil.example/"><input name="x" value="leak"></form>
<div>Second <u>line</u></div>`;

async function paste(page, html, text) {
  await page.evaluate(
    ([html, text]) => {
      const dt = new DataTransfer();
      dt.setData('text/html', html);
      dt.setData('text/plain', text);
      const target = document.querySelector('#editor .ProseMirror') || document.querySelector('#editor [contenteditable]');
      target.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
    },
    [html, text],
  );
}

test('pasting hostile HTML keeps only text and safe structure', async ({ page, app }) => {
  await page.click('#editor .doc-block');
  await paste(page, HOSTILE, 'Quarterly results');
  await expect(page.locator('#editor')).toContainText('Second line');

  const editor = page.locator('#editor');
  for (const tag of ['img', 'script', 'iframe', 'svg', 'object', 'form', 'input', 'style', 'meta'])
    await expect(editor.locator(tag), tag).toHaveCount(0);
  await expect(editor.locator('[onclick], [onerror], [onload], a[href^="javascript"]')).toHaveCount(0);
  expect(await page.evaluate(() => window.__xss)).toBeUndefined();

  await expect.poll(async () => blockTexts(await coreDocument(app)).join(' | ')).toContain('Second line');
  const doc = await coreDocument(app);
  const json = JSON.stringify(doc);
  expect(json).not.toContain('javascript:');
  expect(json).not.toContain('evil.example');
  expect(json).not.toContain('tracker.example');
  expect(json).not.toContain('leak');
  const runs = doc.sections.flatMap((s) => s.blocks).flatMap((b) => b.content.inlines || []);
  const unsafe = runs.find((r) => r.text && r.text.includes('unsafe link'));
  expect(unsafe.marks?.link).toBeUndefined();
  const safe = runs.find((r) => r.text === 'safe link');
  expect(safe.marks.link).toBe('https://www.bb.org.bd/');
  // The fixture also checks that no request left the app.
});

test('links open only through the app core, never in the window', async ({ page, app }) => {
  await page.click('#editor .doc-block');
  await paste(page, '<p><a href="https://www.bb.org.bd/">central bank</a></p>', 'central bank');
  await page.click('#editor .safe-link');
  await expect(page.locator('#popover-safe-link')).toBeVisible();
  await expect(page.locator('#safe-link-url')).toHaveText('https://www.bb.org.bd/');
  await page.click('#safe-link-open');
  await expect.poll(async () => (await app.host()).links).toEqual(['https://www.bb.org.bd/']);
  expect(page.url()).toBe(`${app.origin}/`);
});

test('the page refuses inline scripts and remote loads (CSP)', async ({ page, app }) => {
  expect(page.url()).toBe(`${app.origin}/`);
  const csp = (await page.request.get(`${app.origin}/`)).headers()['content-security-policy'];
  expect(csp).toContain("script-src 'self'");
  expect(csp).not.toContain('unsafe-');
  // Code that DevTools runs for the test is exempt from the page's CSP, so
  // each check makes the page itself compile code later, as an attacker's
  // injected markup would.
  const result = await page.evaluate(async () => {
    const s = document.createElement('script');
    s.textContent = 'window.__inline = 1';
    document.head.appendChild(s);
    // eslint-disable-next-line no-implied-eval
    setTimeout('window.__timer = 1', 0);
    const img = document.createElement('img');
    img.setAttribute('onerror', 'window.__handler = 1');
    img.src = 'blob:invalid';
    document.body.appendChild(img);
    await new Promise((r) => setTimeout(r, 300));
    img.remove();
    return { inline: window.__inline, timer: window.__timer, handler: window.__handler };
  });
  expect(result).toEqual({});
});

test('dropping a file on the window does nothing', async ({ page, app }) => {
  const before = JSON.stringify(await coreDocument(app));
  await page.evaluate(() => {
    const dt = new DataTransfer();
    dt.items.add(new File(['<script>window.__xss=9</script>'], 'evil.html', { type: 'text/html' }));
    const target = document.querySelector('#editor .doc-block');
    for (const type of ['dragenter', 'dragover', 'drop']) target.dispatchEvent(new DragEvent(type, { dataTransfer: dt, bubbles: true, cancelable: true }));
  });
  await page.waitForTimeout(500);
  expect(JSON.stringify(await coreDocument(app))).toBe(before);
  expect(page.url()).toBe(`${app.origin}/`);
});
