// Headings, lists and formatting: the window shows what the app core will
// answer, and sends the core's command for it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { askedBlocks, isAsked, spacingFields } from '../../src/restyle.js';
import { runCase } from './restylecases.mjs';

const cases = JSON.parse(readFileSync(new URL('../../../../../docs/samples/restyle-cases.json', import.meta.url)));

for (const c of cases) {
  test(`restyle: ${c.name}`, () => {
    const { ask, after } = runCase(c);
    assert.deepEqual(ask, c.ask);
    assert.deepEqual(after, c.after);
  });
}

test('a command goes in place of an edit only when it covers all of it', () => {
  const ask = { cmd: 'set_text_kind', blocks: ['a'], kind: 'paragraph', ids: ['b'] };
  assert.deepEqual([...askedBlocks(ask)], ['a', 'b']);
  assert.ok(isAsked(ask, [{ op: 'replace_block', block: { id: 'a' } }, { op: 'insert_block', block: { id: 'b' } }]));
  assert.ok(isAsked(ask, [{ op: 'set_block_format', block: 'a' }]));
  assert.ok(!isAsked(ask, [{ op: 'replace_block', block: { id: 'c' } }]));
  assert.ok(!isAsked(ask, [{ op: 'replace_block', block: { id: 'a' } }, { op: 'set_canvas', section: 's' }]));
});

test('what has no field of its own is not asked for', () => {
  assert.deepEqual(spacingFields({ keep_with_next: undefined, space_before_pt: undefined, line_percent: 120 }), { keep_with_next: false, line_percent: 120, automatic: ['space_before'] });
  assert.equal(spacingFields({ tabs: [] }), null);
});
