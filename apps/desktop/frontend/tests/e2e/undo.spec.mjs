// The gap fixes of Phase 15: one list of undo steps for the whole file, live
// values that follow their cells, and wrong names refused with the choices.
import { test, expect, coreDocument, blockTexts, fillReport } from './fixtures.mjs';

const pill = (reference) => ({ id: 'p1', content: { type: 'paragraph', inlines: [{ type: 'text', text: 'Total ' }, { type: 'data_pill', reference }] } });
const reference = async (app) => (await coreDocument(app)).sections[0].blocks[0].content.inlines.find((i) => i.type === 'data_pill').reference;
const amount = async (app) => (await app.ipc({ cmd: 'resolve_pills', references: [await reference(app)] })).values[0];
/** Has the window read the file again after changes made past it. */
async function reread(page) {
  await page.evaluate(() => {
    document.getElementById('btn-redo').disabled = false;
  });
  await page.click('#btn-redo');
  await expect(page.locator('#btn-undo')).toBeEnabled();
}

test('Undo on the pages takes back text and cells, the newest first', async ({ page, app }) => {
  await fillReport(app, page, [{ id: 'p1', content: { type: 'paragraph', inlines: [{ type: 'text', text: 'Before' }] } }]);
  await app.ipc({ cmd: 'edit', label: 'Typing', commands: [{ op: 'replace_block', block: { id: 'p1', content: { type: 'paragraph', inlines: [{ type: 'text', text: 'After' }] } } }] });
  await app.ipc({ cmd: 'calc_set_cell', sheet: 'Sheet1', row: 1, col: 1, input: '42' });
  await reread(page);
  const cell = async () => (await app.ipc({ cmd: 'resolve_pills', references: ['Sheet1!A1'] })).values[0];
  await expect.poll(cell).toBe('42');

  await page.click('#btn-undo');
  await expect(page.locator('.toast').last()).toContainText('Undone:');
  await expect.poll(cell).not.toBe('42');
  expect(blockTexts(await coreDocument(app))[0]).toBe('After');
  await page.click('#btn-undo');
  await expect.poll(async () => blockTexts(await coreDocument(app))[0]).toBe('Before');
  await page.click('#btn-redo');
  await page.click('#btn-redo');
  await expect.poll(cell).toBe('42');
  expect(blockTexts(await coreDocument(app))[0]).toBe('After');
});

test('a live value follows its cell, and a wrong name changes nothing', async ({ page, app }) => {
  await app.ipc({ cmd: 'calc_set_cells', sheet: 'Sheet1', top: 1, left: 1, rows: [['100'], ['200']] });
  await fillReport(app, page, [pill('Sheet1!A2')]);
  expect(await amount(app)).toBe('200');
  await app.ipc({ cmd: 'calc_insert_rows', sheet: 'Sheet1', at: 1, count: 1 });
  expect(await reference(app)).toBe('Sheet1!A3');
  expect(await amount(app)).toBe('200');

  const refused = await app.ipc({ cmd: 'edit', label: 'x', commands: [{ op: 'replace_block', block: pill('Deposits[Amount]') }] });
  expect(refused.kind).toBe('error');
  expect(refused.message).toContain('No table called Deposits');
  expect(await reference(app)).toBe('Sheet1!A3');

  // Undo in Calc takes the row and the live value back together.
  await reread(page);
  await app.workspace('calc');
  await page.click('#btn-undo');
  await expect.poll(() => reference(app)).toBe('Sheet1!A2');
  expect(await amount(app)).toBe('200');
});
