// Phase 14 on the pages: free-layout pages, text around pictures, the picture
// tools, and sidebars. Phase 15: linked frames.
import { test, expect, coreDocument, blockTexts, fillReport } from './fixtures.mjs';

// Wide enough that no group of the ribbon is folded away.
test.use({ startEditor: 'pages', viewport: { width: 1700, height: 950 } });

const PT = 96 / 72; // pixels
const MM = 96 / 25.4;
const LONG = 'The text of this report goes on for a good while beside it. '.repeat(12).trim();
// One grey pixel.
const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNoAAAAggCBd81ytgAAAABJRU5ErkJggg==';

const paragraph = (id, words) => ({ id, content: { type: 'paragraph', inlines: [{ type: 'text', text: words }] } });
const ribbon = (page, name) => page.locator('#ribbon').getByRole('button', { name, exact: true });
const change = (page, id, value) => page.locator(id).fill(value).then(() => page.locator(id).press('Enter'));

/** Presses a tool of the Frame tab, then drags on `sheet` (millimetres). */
async function draw(page, sheet, tool, [x, y], [right, bottom]) {
  await page.click(tool === 'link' ? '#frame-link' : `#frame-draw-${tool}`);
  const box = await sheet.boundingBox();
  await page.mouse.move(box.x + x * MM, box.y + y * MM);
  await page.mouse.down();
  await page.mouse.move(box.x + right * MM, box.y + bottom * MM, { steps: 6 });
  await page.mouse.up();
}

test('a cover is drawn: a text frame, a shape behind it, and undone', async ({ page, app }) => {
  await fillReport(app, page, [paragraph('p1', 'The report.')]);
  const cover = async () => (await coreDocument(app)).sections.find((s) => s.canvas);
  await page.click('#rtab-document-insert');
  await ribbon(page, 'Free-layout page').click();
  await page.locator('#pop-menu').getByRole('menuitem', { name: 'Before this section' }).click();
  await expect(page.locator('#rtab-document-frame')).toBeVisible();
  await expect.poll(async () => (await coreDocument(app)).sections[0].canvas?.pages.length).toBe(1);
  const sheet = page.locator('.live-page').first();
  await expect(sheet).toBeInViewport();

  await draw(page, sheet, 'text', [30, 30], [110, 60]);
  await expect.poll(async () => (await cover()).canvas.pages[0].frames.length).toBe(1);
  await page.keyboard.type('Annual report');
  await expect.poll(async () => blockTexts(await coreDocument(app))[0]).toBe('Annual report');
  expect((await cover()).canvas.pages[0].frames[0].rect).toEqual({ x: 300, y: 300, w: 800, h: 300 });

  await draw(page, sheet, 'rectangle', [20, 20], [120, 70]);
  const kinds = async () => (await cover()).canvas.pages[0].frames.map((f) => f.content.type);
  await expect.poll(kinds).toEqual(['blocks', 'shape']);
  await page.click('#frame-layer-back');
  await expect.poll(kinds).toEqual(['shape', 'blocks']);
  await expect(page.locator('#frames-reading .frame-words')).toHaveText(['Annual report']);
  await page.click('#btn-undo');
  await expect.poll(kinds).toEqual(['blocks', 'shape']);
});

test('text runs on in a linked frame, and Unlink ends it', async ({ page, app }) => {
  await fillReport(app, page, [paragraph('p1', 'The report.')]);
  const canvas = async () => (await coreDocument(app)).sections.find((s) => s.canvas)?.canvas;
  const kinds = async () => (await canvas()).pages[0].frames.map((f) => f.content.type);
  await page.click('#rtab-document-insert');
  await ribbon(page, 'Free-layout page').click();
  await page.locator('#pop-menu').getByRole('menuitem', { name: 'Before this section' }).click();
  await expect.poll(async () => (await canvas())?.pages.length).toBe(1);
  const sheet = page.locator('.live-page').first();

  await draw(page, sheet, 'text', [20, 30], [90, 60]);
  await expect.poll(kinds).toEqual(['blocks']);
  await page.keyboard.type('One two three four five six seven eight nine ten. '.repeat(8));
  await expect(page.locator('#frames-warnings')).toContainText('Not all', { timeout: 30_000 });

  // A drag with Link pressed makes the next frame, as wide as the first.
  await draw(page, sheet, 'link', [110, 30], [170, 100]);
  await expect.poll(kinds).toEqual(['blocks', 'linked']);
  const [first, second] = (await canvas()).pages[0].frames;
  expect(second.content.from).toBe(first.id);
  expect(second.rect.w).toBe(first.rect.w);
  await expect(page.locator('#frames-warnings')).not.toContainText('Not all');
  await expect(page.locator('.frame-link-mark')).toHaveText(['1 of 2', '2 of 2']);

  // The text reads on from the first frame to the second.
  const line = await app.ipc({ cmd: 'live_place', block: (await canvas()).pages[0].frames[0].content.blocks[0], slot: 'body', offset: 395 });
  expect(line.caret.at.x).toBeGreaterThan(second.rect.x / 10 / 25.4 * 72 - 1);

  const box = await sheet.boundingBox();
  await page.mouse.click(box.x + 130 * MM, box.y + 34 * MM);
  await page.click('#frame-unlink');
  await expect.poll(kinds).toEqual(['blocks', 'blocks']);
  await expect(page.locator('#frames-warnings')).toContainText('Not all');
  await page.click('#btn-undo');
  await expect.poll(kinds).toEqual(['blocks', 'linked']);
});

test('text goes around a picture, which is cropped, turned and bordered', async ({ page, app }) => {
  const { asset } = await app.ipc({ cmd: 'add_image', data_base64: PNG });
  const picture = { id: 'pic', content: { type: 'image', asset, alt: 'Grey', width: 40 } };
  await fillReport(app, page, [paragraph('p1', 'Above.'), picture, paragraph('p2', LONG)]);
  const now = async () => (await coreDocument(app)).sections[0].blocks.find((b) => b.id === 'pic').content;
  const figure = async () => (await app.ipc({ cmd: 'live_figures', pages: [0] })).figures.find((f) => f.block === 'pic');

  const box = await page.locator('.live-page').first().boundingBox();
  const at = await figure();
  await page.mouse.click(box.x + ((at.left + at.right) / 2) * PT, box.y + ((at.top + at.bottom) / 2) * PT);
  await page.click('#rtab-document-picture');
  await page.click('#picture-wrap');
  await expect.poll(async () => [(await now()).place, (await now()).wrap]).toEqual(['right', true]);
  await expect(page.locator('#picture-wrap')).toHaveAttribute('aria-pressed', 'true');

  await change(page, '#picture-crop-left', '25');
  await expect.poll(async () => (await now()).crop?.left).toBe(250);
  await page.click('#picture-turn-right');
  await expect.poll(async () => (await now()).rotate).toBe(90);
  await change(page, '#picture-border-width', '1');
  await expect.poll(async () => (await now()).border?.width).toBe(10);
  await page.click('#btn-undo');
  await expect.poll(async () => (await now()).border).toBeUndefined();

  await page.click('#picture-place-center');
  await expect.poll(async () => (await now()).wrap ?? false).toBe(false);
});

test('a key figure stands beside the text, moves and becomes text again', async ({ page, app }) => {
  await fillReport(app, page, [paragraph('p1', LONG), paragraph('p2', 'Below.')]);
  const { caret } = await app.ipc({ cmd: 'live_place', block: 'p1', slot: 'body', offset: 20 });
  const sheet = await page.locator('.live-page').first().boundingBox();
  await page.mouse.click(sheet.x + caret.at.x * PT, sheet.y + ((caret.at.top + caret.at.bottom) / 2) * PT);
  await page.click('#rtab-document-insert');
  await ribbon(page, 'Key figure').click();
  await expect(page.locator('#rtab-document-sidebar')).toBeVisible();
  await page.keyboard.type('42%');
  const box = async () => (await coreDocument(app)).sections[0].blocks[1];
  await expect.poll(async () => blockTexts(await coreDocument(app))[1]).toBe('42%');
  expect((await box()).sidebar).toMatchObject({ side: 'right', text: 'key_figure' });

  await page.click('#rtab-document-sidebar');
  await page.click('#sidebar-side-left');
  await expect.poll(async () => (await box()).sidebar?.side).toBe('left');
  await ribbon(page, 'Into the text').click();
  await expect.poll(async () => (await box()).sidebar).toBeUndefined();
  await expect(page.locator('#rtab-document-sidebar')).toBeHidden();
  expect(blockTexts(await coreDocument(app))[1]).toBe('42%');
});
