// Phase 11 part 2: pasting from Word and Excel keeps tables, pictures and
// formatting, as one undo step; the Paste menu gives the other ways.
import { test, expect, coreDocument, blockTexts } from './fixtures.mjs';

const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
const PNG_HEX = Buffer.from(PNG, 'base64').toString('hex');

const WORD = `<html><head><style><!--
p.MsoNormal {font-size:11.0pt; font-family:"Noto Sans",sans-serif;}
--></style></head><body><!--StartFragment--><h1>Capital plan</h1>
<p class=MsoNormal align=center style='text-align:center'>The <b>ratio</b> is <span style='color:red;background:yellow'>12.5</span></p>
<p class=MsoListParagraph style='mso-list:l0 level1 lfo1'><span style='mso-list:Ignore'>·<span>&nbsp; </span></span>First</p>
<p class=MsoListParagraph style='mso-list:l0 level2 lfo1'><span style='mso-list:Ignore'>o<span>&nbsp; </span></span>Under it</p>
<table><tr><td><p class=MsoNormal><b>Item</b></p></td><td><p class=MsoNormal align=right>2025</p></td></tr>
<tr><td><p class=MsoNormal>=1+1</p></td><td><p class=MsoNormal align=right>1,250.50</p></td></tr></table>
<p class=MsoNormal><img width=300 src="file:///C:/Temp/clip_image001.png" alt="Trend"></p><!--EndFragment--></body></html>`;
const RTF = `{\\rtf1\\ansi a {\\*\\shppict{\\pict\\pngblip ${PNG_HEX}}}{\\nonshppict{\\pict\\wmetafile8 0102}}}`;

/** Pastes into `selector` what another app copied; `png`: with a picture. */
async function paste(page, { html = '', text = '', rtf = '', png = null }, selector = '#editor .ProseMirror') {
  await page.locator(selector).evaluate(
    (el, { html, text, rtf, png }) => {
      const dt = new DataTransfer();
      if (html) dt.setData('text/html', html);
      if (text) dt.setData('text/plain', text);
      if (rtf) dt.setData('text/rtf', rtf);
      if (png) dt.items.add(new File([Uint8Array.from(atob(png), (c) => c.charCodeAt(0))], 'image.png', { type: 'image/png' }));
      el.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
    },
    { html, text, rtf, png },
  );
}

const contents = async (app) => (await coreDocument(app)).sections.flatMap((s) => s.blocks).map((b) => b.content);
const kinds = async (app) => (await contents(app)).map((c) => c.type);
const tables = async (app) => (await app.ipc({ cmd: 'calc_overview' })).tables.map((t) => t.name);

test('a copy from Word keeps its look, lists, table and picture, in one undo step', async ({ page, app }) => {
  await page.click('#editor .doc-block');
  await paste(page, { html: WORD, text: 'Capital plan', rtf: RTF });
  await expect.poll(() => kinds(app)).toEqual(['heading', 'paragraph', 'list', 'table', 'image', 'paragraph']);
  const [, para, list, table, image] = await contents(app);
  expect(para.align).toBe('center');
  expect(para.inlines.find((i) => i.text === 'ratio').marks).toMatchObject({ bold: true, font: 'Noto Sans', size_half_pt: 22 });
  expect(para.inlines.find((i) => i.text === '12.5').marks).toMatchObject({ color: '#ff0000', highlight: '#ffff00' });
  expect(list.items[0].inlines[0].text).toBe('First');
  expect(list.items[0].children[0].inlines[0].text).toBe('Under it');
  expect(image.alt).toBe('Trend');

  // The table is a new Calc table; text that looks like a formula is text.
  expect(await tables(app)).toEqual([table.table]);
  const cells = (await app.ipc({ cmd: 'calc_cells', sheet: 'Document tables', top: 1, left: 1, rows: 2, cols: 2 })).cells;
  expect(cells.map((r) => r.map((c) => c.text))).toEqual([['Item', '2025'], ['=1+1', '1,250.50']]);
  expect(cells[1][0].formula).toBeNull();
  expect(cells[1][1]).toMatchObject({ kind: 'number', look: { align: 'right' } });

  await page.click('#btn-undo');
  await expect.poll(() => kinds(app)).toEqual(['paragraph']);
  expect(await tables(app)).toEqual([]);
});

test('Paste options change the paste just made', async ({ page, app }) => {
  await page.click('#editor .doc-block');
  await paste(page, { html: WORD, text: 'Capital plan\nThe ratio', rtf: RTF });
  const options = page.locator('#paste-options');
  await options.click();
  await expect(page.locator('#pop-menu button', { hasText: 'As a picture' })).toBeDisabled();
  await page.locator('#pop-menu button', { hasText: "Match the report's style" }).click();
  // The paste is taken back and put in again: wait for the second part.
  await expect.poll(async () => (await contents(app))[1]?.align).toBe('start');
  const [, para] = await contents(app);
  expect(JSON.stringify(await contents(app))).not.toContain('Noto Sans');
  expect(para.inlines.find((i) => i.text === 'ratio').marks).toEqual({ bold: true });
  expect(await tables(app)).toHaveLength(1);

  await options.click();
  await page.locator('#pop-menu button', { hasText: 'Text only' }).click();
  await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Capital plan', 'The ratio']);
  expect(await tables(app)).toEqual([]);

  // Typing afterwards ends the offer.
  await page.click('#editor .doc-block');
  await page.keyboard.type('x');
  await expect(options).toBeHidden();
});

test('the Paste button sets how the next Ctrl+V comes in', async ({ page, app }) => {
  await page.click('#editor .doc-block');
  await page.locator('#editor .ProseMirror').press('Control+Alt+v');
  await page.locator('#pop-menu button', { hasText: 'As a picture' }).click();
  await expect(page.locator('#paste-next')).toContainText('As a picture: press Ctrl+V');
  // Excel gives its cells as HTML and as a picture.
  await paste(page, { html: '<table><tr><td>a</td><td>1</td></tr><tr><td>b</td><td>2</td></tr></table>', text: 'a\t1', png: PNG });
  await expect.poll(() => kinds(app)).toEqual(['image', 'paragraph']);
  await expect(page.locator('#paste-next')).toBeHidden();
  expect(await tables(app)).toEqual([]);
});

test('pictures on the web are left out, not fetched', async ({ page, app }) => {
  await page.click('#editor .doc-block');
  await paste(page, { html: '<p>Text <img src="https://tracker.example/big.png" width="200"></p>', text: 'Text' });
  await expect(page.locator('.toast')).toContainText('never downloads from the web');
  await expect.poll(async () => blockTexts(await coreDocument(app)).join('')).toContain('Text');
  expect(JSON.stringify(await coreDocument(app))).not.toContain('tracker.example');
  // The fixture also checks that no request left the app.
});

test.describe('on the pages', () => {
  test.use({ startEditor: 'pages' });
  test('a table goes in at the caret, and can be changed to text', async ({ page, app }) => {
    await page.evaluate(() => document.getElementById('btn-view-classic').click());
    await page.click('#editor .doc-block');
    await page.keyboard.type('Funding stayed stable');
    await page.evaluate(() => document.getElementById('btn-view-pages').click());
    const sheet = page.locator('#live-pages .live-page[data-page="0"]');
    await expect(sheet.locator('.live-page-img')).toHaveAttribute('src', /^blob:/, { timeout: 30_000 });
    // The first key puts the caret at the report's start.
    await page.locator('#page-editor').press('Control+End');
    await page.locator('#page-editor').press('Control+End');
    await expect(sheet.locator('.live-caret')).toBeVisible();
    await paste(page, { html: '<table><tr><td>a</td><td>1</td></tr><tr><td>b</td><td>2</td></tr></table>', text: 'a\t1' }, '#page-editor');
    await expect.poll(() => kinds(app)).toEqual(['paragraph', 'table', 'paragraph']);
    await expect(page.locator('#classic-editor')).toBeHidden();
    await page.click('#paste-options');
    await page.locator('#pop-menu button', { hasText: 'Text only' }).click();
    await expect.poll(async () => blockTexts(await coreDocument(app))).toEqual(['Funding stayed stablea\t1']);
    expect(await tables(app)).toEqual([]);
  });
});
