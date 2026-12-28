// Phase WP: line spacing, space and indents from the Home tab.
import { test, expect, coreDocument, fillReport } from './fixtures.mjs';

const paragraph = (id, text) => ({ id, content: { type: 'paragraph', inlines: [{ type: 'text', text }] } });
const formats = async (app) => (await coreDocument(app)).sections[0].blocks.map((b) => b.format ?? null);

test.use({ startEditor: 'pages' });

async function selectAll(page) {
  await page.locator('#page-input').focus();
  await page.keyboard.press('Control+a');
}

// Three paragraphs: the two put in, and the empty one of a new report.
test('the menu, the buttons and the window space what is selected', async ({ page, app }) => {
  await fillReport(app, page, [paragraph('p1', 'One'), paragraph('p2', 'Two')]);
  await expect(page.locator('.live-page-img').first()).toHaveAttribute('src', /blob:/);
  await selectAll(page);
  await page.click('#fmt-spacing');
  await page.click('#pop-menu .menu-item:has-text("1.5 lines")');
  await expect.poll(() => formats(app)).toEqual(Array(3).fill({ line_percent: 150 }));

  await selectAll(page);
  await page.click('#fmt-indent-more');
  await expect.poll(() => formats(app)).toEqual(Array(3).fill({ line_percent: 150, indent_start_tenths_mm: 100 }));
  await page.keyboard.press('Control+z');
  await expect.poll(() => formats(app)).toEqual(Array(3).fill({ line_percent: 150 }));

  await selectAll(page);
  await page.click('#fmt-spacing');
  await page.click('#pop-menu .menu-item:has-text("Paragraph window")');
  await expect(page.locator('#modal-calc-title')).toHaveText('Paragraph');
  await page.fill('#pf-line', '9');
  await page.click('#modal-calc .btn-primary');
  await expect(page.locator('#modal-calc')).toBeVisible();
  await page.fill('#pf-line', '1.5');
  await page.fill('#pf-after', '0');
  await page.selectOption('#pf-special', 'hanging');
  await page.fill('#pf-by', '12.7');
  await page.click('#modal-calc .btn-primary');
  await expect.poll(() => formats(app)).toEqual(Array(3).fill({ space_after_pt: 0, line_percent: 150, first_line_tenths_mm: -127 }));
});

test('the ruler has its marks along the text, where the tab stops are', async ({ page, app }) => {
  const format = { indent_start_tenths_mm: 100, tabs: [{ at_tenths_mm: 500 }] };
  await fillReport(app, page, [{ ...paragraph('p1', 'One'), format }]);
  await page.locator('#page-input').focus();
  await page.keyboard.press('Control+Home');
  await expect(page.locator('.ruler-tab')).toBeVisible({ timeout: 30_000 });
  // Each mark's place in mm from the ruler's left edge.
  const places = await page.locator('.dg-ruler.across .ruler-scale').evaluate((scale) => {
    const mm = (el) => (el.getBoundingClientRect().left - scale.getBoundingClientRect().left) / Number(scale.parentNode.dataset.pxPerMm);
    const middle = (el) => mm(el) + el.getBoundingClientRect().width / 2 / Number(scale.parentNode.dataset.pxPerMm);
    const all = (q) => [...scale.querySelectorAll(q)];
    return { ticks: all('.ruler-tick').slice(0, 5).map(mm), indent: middle(all('.ruler-indent')[1]), tab: middle(all('.ruler-tab')[0]) };
  });
  places.ticks.forEach((at, i) => expect(at).toBeCloseTo(i * 5, 0));
  expect(places.indent).toBeCloseTo(10, 0);
  expect(places.tab).toBeCloseTo(50, 0);

  // A stop dragged along the ruler and let go on it.
  const stop = await page.locator('.ruler-tab').boundingBox();
  const [x, y] = [stop.x + stop.width / 2, stop.y + stop.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + (20 * 96) / 25.4, y, { steps: 4 });
  await page.mouse.up();
  const at = async () => (await formats(app))[0].tabs.map((t) => t.at_tenths_mm);
  await expect.poll(async () => Math.abs((await at())[0] - 700)).toBeLessThanOrEqual(10);
});

test('margins are dragged on both rulers, in the units picked', async ({ page, app }) => {
  await fillReport(app, page, [paragraph('p1', 'One')]);
  await page.locator('#page-input').focus();
  await page.keyboard.press('Control+Home');
  const [across, down] = [page.locator('.dg-ruler.across'), page.locator('.dg-ruler.down')];
  await expect(across).toBeVisible({ timeout: 30_000 });
  await expect(down).toBeVisible();
  const setup = async () => {
    const { state } = await app.ipc({ cmd: 'document' });
    return state.page_looks['report-body'].setup.margins;
  };
  const before = await setup();

  // The left ruler's zero is where the text starts, down the page's edge.
  const sheet = await page.locator('.live-page').first().boundingBox();
  const scale = await down.locator('.ruler-scale').boundingBox();
  const px = 96 / 25.4;
  expect((scale.y - sheet.y) / px).toBeCloseTo(before.top, 0);
  expect(scale.x - sheet.x).toBeLessThan(5);
  await expect(down.locator('.ruler-tick.big').nth(3)).toHaveText('3');
  expect(((await down.locator('.ruler-tick.big').nth(3).boundingBox()).y - scale.y) / px).toBeCloseTo(30, 0);

  const drag = async (edge, dx, dy) => {
    const box = await edge.boundingBox();
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + dx * px, y + dy * px, { steps: 4 });
    await expect(page.locator('.ruler-guide')).toBeVisible();
    await page.mouse.up();
    await expect(page.locator('.ruler-guide')).toHaveCount(0);
  };
  await drag(across.locator('[data-side="left"]'), 10, 0);
  await expect.poll(async () => (await setup()).left).toBeCloseTo(before.left + 10, 0);
  await expect.poll(async () => ((await across.boundingBox()).x - sheet.x) / px).toBeCloseTo(before.left + 10, 0);
  await drag(down.locator('[data-side="top"]'), 0, 8);
  await expect.poll(async () => (await setup()).top).toBeCloseTo(before.top + 8, 0);

  // One undo step each.
  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await setup()).top).toBe(before.top);
  await page.keyboard.press('Control+z');
  await expect.poll(setup).toEqual(before);

  // Inches on the rulers and in the window; what is not touched stays.
  await page.click('#rtab-document-view');
  await page.selectOption('#view-units', 'inch');
  await expect.poll(async () => ((await down.locator('.ruler-tick.big').nth(1).boundingBox())?.y - (await down.boundingBox()).y) / px).toBeCloseTo(25.4, 0);
  await page.click('#rtab-document-layout');
  await page.click('#ribbon .rb[data-label="Page setup"]');
  await expect(page.locator('#ps-left')).toHaveValue(String(Number((before.left / 25.4).toFixed(3))));
  await page.fill('#ps-right', '1');
  await page.click('#modal-calc .btn-primary');
  await expect.poll(setup).toEqual({ ...before, right: 25.4 });
  await app.ipc({ cmd: 'set_writing_settings', units: 'auto' });
});
