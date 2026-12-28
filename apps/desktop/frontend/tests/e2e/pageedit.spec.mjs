// Phase 7 part 3: the page editor. The window opens on the real pages; a
// click puts a blinking caret on them, a selection is shaded across pages,
// and View switches between the page editor and the classic one. Part 4:
// the keyboard moves the caret, Shift selects and Ctrl+C copies. Phase 9
// part 1: typing and deleting on the pages; part 2: Enter, empty lines,
// undo, cut and paste; part 3: formatting and typing in lists; part 4:
// input methods (Bangla, Arabic) and joined letters.
import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

test.use({ startEditor: 'pages' });

const page1 = '#live-pages .live-page[data-page="0"]';
const page2 = '#live-pages .live-page[data-page="1"]';

/** Types a short report over two pages in the classic editor, then goes
 * back to the pages through the View tab. */
async function twoPageReport(page) {
  await page.click('#rtab-document-view');
  await page.click('#btn-view-classic');
  await expect(page.locator('#classic-editor')).toBeVisible();
  await page.click('#editor .doc-block');
  await page.keyboard.type('Funding stayed stable through the year.');
  await page.keyboard.press('Control+Enter');
  await page.keyboard.type('Second page text');
  await page.click('#rtab-document-view');
  await page.click('#btn-view-pages');
  await expect(page.locator('#page-editor')).toBeVisible();
  await expect(page.locator('#live-pages .live-page')).toHaveCount(2, { timeout: 30_000 });
  await expect(page.locator(`${page2} .live-page-img`)).toHaveAttribute('src', /^blob:/, { timeout: 30_000 });
}

/** Scrolls a page's top onto the screen and gives its box there. */
async function onScreen(page, selector) {
  await page.locator(selector).evaluate((el) => el.scrollIntoView({ block: 'start' }));
  return page.locator(selector).boundingBox();
}

test('the window opens on the pages, with the classic editor under View', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await expect(page.locator('#page-editor')).toBeVisible();
  await expect(page.locator('#classic-editor')).toBeHidden();
  await expect(page.locator('#live-pages .live-caret')).toBeVisible({ timeout: 30_000 });
  await page.click('#rtab-document-view');
  await expect(page.locator('#btn-view-pages')).toHaveAttribute('aria-pressed', 'true');
  await page.click('#btn-view-classic');
  await expect(page.locator('#classic-editor')).toBeVisible();
  await expect(page.locator('#page-editor')).toBeHidden();
  await expect(page.locator('#btn-view-classic')).toHaveAttribute('aria-pressed', 'true');
});

test('the editor picked under View is the one the window starts with', async ({ page, app }) => {
  const classic = page.locator('#classic-editor');
  const kept = async () => (await app.ipc({ cmd: 'writing_settings' })).classic_editor;
  await page.click('#rtab-document-view');
  await page.click('#btn-view-classic');
  await expect.poll(kept).toBe(true);
  await page.goto(`${app.origin}/`);
  await expect(classic).toBeVisible();
  // The cursor is ready there: the report takes what is typed.
  await page.locator('#editor .ProseMirror').click();
  await page.keyboard.type('Typed after the restart');
  await expect(page.locator('#editor')).toContainText('Typed after the restart');

  await page.click('#rtab-document-view');
  await page.click('#btn-view-pages');
  await expect.poll(kept).toBe(false);
  await page.goto(`${app.origin}/`);
  await expect(page.locator('#live-pages .live-caret')).toBeVisible({ timeout: 30_000 });
  await expect(classic).toBeHidden();
});

test('a click puts a blinking caret on the page and a selection runs across pages', async ({ page, app }) => {
  expect(app.origin).toBeTruthy();
  await twoPageReport(page);

  // A click near the start of page 1's first line lands in its text (in
  // the middle of the page it would land after the short line's end).
  const box1 = await onScreen(page, page1);
  await page.mouse.click(box1.x + 130, box1.y + 110);
  const caret1 = page.locator(`${page1} .live-caret`);
  await expect(caret1).toBeVisible();
  await expect(caret1).toHaveClass(/blink/);

  // Shift+click on page 2 shades from the caret to there, on both pages,
  // and moves the caret to page 2.
  const box2 = await onScreen(page, page2);
  await page.keyboard.down('Shift');
  await page.mouse.click(box2.x + box2.width / 2, box2.y + 110);
  await page.keyboard.up('Shift');
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  await expect(caret1).toBeHidden();
  await expect(page.locator(`${page1} .live-shade-box`).first()).toBeVisible();
  await expect(page.locator(`${page2} .live-shade-box`).first()).toBeVisible();

  // Dragging on page 1 alone starts a new selection there.
  const again = await onScreen(page, page1);
  await page.mouse.move(again.x + 120, again.y + 110);
  await page.mouse.down();
  await page.mouse.move(again.x + 300, again.y + 112, { steps: 5 });
  await page.mouse.up();
  await expect(page.locator(`${page2} .live-shade-box`)).toHaveCount(0);
  await expect(page.locator(`${page1} .live-shade-box`).first()).toBeVisible();
});

test('typing on the pages changes the report there (Phase 9 part 1)', async ({ page, app }) => {
  await twoPageReport(page);
  const box2 = await onScreen(page, page2);
  await page.mouse.click(box2.x + box2.width / 2, box2.y + 110);
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  const last = async () => blockTexts(await coreDocument(app)).at(-1);

  // Letters go into the second page's paragraph, where the caret was, and
  // the pages stay on show with the caret on them.
  await page.keyboard.type('XY');
  await expect.poll(last).toContain('XY');
  await expect(page.locator('#page-editor')).toBeVisible();
  await expect(page.locator('#classic-editor')).toBeHidden();
  const texts = blockTexts(await coreDocument(app));
  expect(texts[0]).toBe('Funding stayed stable through the year.');
  const second = texts[texts.length - 1];
  expect(second.replace('XY', '')).toBe('Second page text');
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();

  // Backspace takes the letter before the caret.
  await page.keyboard.press('Backspace');
  await expect.poll(last).toBe(second.replace('XY', 'X'));

  // Typing over a selection replaces it.
  await page.keyboard.press('Home');
  await page.keyboard.press('Shift+End');
  await page.keyboard.type('Q');
  await expect.poll(last).toBe('Q');
  await expect(page.locator('#classic-editor')).toBeHidden();

});

test('Enter, empty lines, undo, cut and paste on the pages (Phase 9 part 2)', async ({ page, app }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await twoPageReport(page);
  const box2 = await onScreen(page, page2);
  await page.mouse.click(box2.x + box2.width / 2, box2.y + 110);
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  const texts = async () => blockTexts(await coreDocument(app));
  const last = async () => (await texts()).at(-1);

  // Enter at the end makes a new, empty paragraph; the caret stands on
  // its empty line, and typing goes there.
  await page.keyboard.press('End');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await texts()).slice(-2)).toEqual(['Second page text', '']);
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  await page.keyboard.type('New');
  await expect.poll(last).toBe('New');

  // Shift+Enter breaks the line inside the same paragraph.
  await page.keyboard.press('Shift+Enter');
  await page.keyboard.type('Two');
  await expect.poll(last).toBe('NewTwo');
  const lastBlock = async () => (await coreDocument(app)).sections.at(-1).blocks.at(-1).content.inlines.map((i) => i.type);
  await expect.poll(lastBlock).toContain('line_break');

  // Undo and redo, on the pages.
  await page.keyboard.press('Control+z');
  await expect.poll(last).not.toBe('NewTwo');
  await page.keyboard.press('Control+y');
  await expect.poll(last).toBe('NewTwo');
  await expect(page.locator('#classic-editor')).toBeHidden();

  // Cut takes the selected line out and copies it.
  await page.keyboard.press('Control+End');
  await page.keyboard.press('Shift+Home');
  await expect(page.locator(`${page2} .live-shade-box`).first()).toBeVisible();
  await page.keyboard.press('Control+x');
  await expect.poll(last).toBe('New');
  expect(app.ipcBodies.some((b) => b.includes('"kind":"live_text"') && b.includes('"text":"Two"'))).toBe(true);

  // Paste puts the clipboard's text in at the caret.
  await page.locator('#page-editor').evaluate((el) => {
    const dt = new DataTransfer();
    dt.setData('text/plain', 'Pasted');
    el.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
  });
  await expect.poll(last).toBe('NewPasted');
  await expect(page.locator('#classic-editor')).toBeHidden();
});

test('input methods and joined letters on the pages (Phase 9 part 4)', async ({ page, app }) => {
  await twoPageReport(page);
  const box2 = await onScreen(page, page2);
  await page.mouse.click(box2.x + box2.width / 2, box2.y + 110);
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  const last = async () => blockTexts(await coreDocument(app)).at(-1);
  expect(await page.evaluate(() => document.activeElement && document.activeElement.id)).toBe('page-input');

  // Letters that arrive as text (a key that types several, AltGr) go in.
  await page.keyboard.insertText('কি');
  await expect.poll(last).toBe('Second page textকি');

  // An input method's keys stay on the pages; the letters it gives go in.
  const input = page.locator('#page-input');
  await input.evaluate((el) => {
    el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Process', keyCode: 229, bubbles: true, cancelable: true }));
    el.dispatchEvent(new CompositionEvent('compositionstart', { data: '', bubbles: true }));
  });
  await expect(input).toHaveClass(/composing/);
  await input.evaluate((el) => el.dispatchEvent(new CompositionEvent('compositionend', { data: 'ক্ষ', bubbles: true })));
  await expect.poll(last).toBe('Second page textকিক্ষ');
  await expect(input).not.toHaveClass(/composing/);
  await expect(page.locator('#classic-editor')).toBeHidden();

  // Backspace takes one character of a conjunct, as it was typed.
  await page.keyboard.press('Backspace');
  await expect.poll(last).toBe('Second page textকিক্');

  // Delete takes a whole letter: a consonant with its vowel sign.
  await page.keyboard.press('Home');
  await page.keyboard.insertText('কো');
  await expect.poll(last).toBe('কোSecond page textকিক্');
  await page.keyboard.press('Home');
  await page.keyboard.press('Delete');
  await expect.poll(last).toBe('Second page textকিক্');
  await expect(page.locator('#classic-editor')).toBeHidden();
});

test('formatting and lists on the pages (Phase 9 part 3)', async ({ page, app }) => {
  await twoPageReport(page);
  const box2 = await onScreen(page, page2);
  await page.mouse.click(box2.x + box2.width / 2, box2.y + 110);
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  const lastBlock = async () => (await coreDocument(app)).sections.at(-1).blocks.at(-1).content;

  // Ctrl+B bolds the selected text; the pages stay on show.
  await page.keyboard.press('Home');
  await page.keyboard.press('Shift+End');
  await page.keyboard.press('Control+b');
  await expect.poll(async () => (await lastBlock()).inlines.every((i) => i.marks && i.marks.bold)).toBe(true);
  await expect(page.locator('#classic-editor')).toBeHidden();

  // The Home tab's button acts on the page selection too.
  await page.click('#rtab-document-home');
  await page.click('#fmt-italic');
  await expect.poll(async () => (await lastBlock()).inlines.every((i) => i.marks && i.marks.italic)).toBe(true);

  // A bullet list from the paragraph; typing and Enter work in its items.
  await page.click('[data-list="bullet"]');
  await expect.poll(async () => (await lastBlock()).items?.length).toBe(1);
  await page.keyboard.press('End');
  await page.keyboard.type('!');
  await page.keyboard.press('Enter');
  await page.keyboard.type('Two');
  const items = async () => ((await lastBlock()).items || []).map((it) => it.inlines.map((i) => i.text).join(''));
  await expect.poll(items).toEqual(['Second page text!', 'Two']);
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  await expect(page.locator('#classic-editor')).toBeHidden();
});

test('the keyboard moves the caret, Shift selects and Ctrl+C copies', async ({ page, app }) => {
  await twoPageReport(page);
  const box1 = await onScreen(page, page1);
  await page.mouse.click(box1.x + 130, box1.y + 110);
  const caret1 = page.locator(`${page1} .live-caret`);
  await expect(caret1).toBeVisible();

  // Home, then Shift+End shades the first line, and Ctrl+C copies it.
  await page.keyboard.press('Home');
  await page.keyboard.press('Shift+End');
  await expect(page.locator(`${page1} .live-shade-box`).first()).toBeVisible();
  await page.keyboard.press('Control+c');
  await expect
    .poll(() => app.ipcBodies.some((b) => b.includes('"kind":"live_text"') && b.includes('"text":"Funding stayed stable through the year."')))
    .toBe(true);

  // Ctrl+End goes to the end of page 2's text; a key without Shift drops
  // the shading; Ctrl+Home comes back to page 1.
  await page.keyboard.press('Control+End');
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  await expect(caret1).toBeHidden();
  await expect(page.locator(`${page1} .live-shade-box`)).toHaveCount(0);
  await page.keyboard.press('ArrowLeft');
  await expect(page.locator(`${page2} .live-caret`)).toBeVisible();
  await page.keyboard.press('Control+Home');
  await expect(caret1).toBeVisible();
});
