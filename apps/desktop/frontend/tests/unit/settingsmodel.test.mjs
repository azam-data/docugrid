// Unit tests for the document settings window and the step forms' settings.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { settingNames, settingRows, settingsFrom } from '../../src/settingsmodel.js';

const period = { name: 'Period', value: { type: 'text', value: 'Q4 2026' } };

test('the window lists the missing settings too, and leaves out those still empty', () => {
  const rows = settingRows([period], ['Branch']);
  assert.deepEqual(rows[1], { name: 'Branch', type: 'text', text: '', missing: true });
  assert.deepEqual(settingsFrom(rows), { settings: [period] });
  rows[1].text = ' Dhaka ';
  assert.deepEqual(settingsFrom(rows).settings[1], { name: 'Branch', value: { type: 'text', value: 'Dhaka' } });
});

test('values are read by their kind', () => {
  const row = (name, type, text) => ({ name, type, text, missing: false });
  assert.deepEqual(settingsFrom([row('Target', 'number', '1,250.5'), row('As at', 'date', '2026-12-31'), row('', 'text', '')]), {
    settings: [
      { name: 'Target', value: { type: 'number', value: 1250.5 } },
      { name: 'As at', value: { type: 'date', value: '2026-12-31' } },
    ],
  });
  for (const bad of [[row('Target', 'number', 'ten')], [row('Target', 'number', '')], [row('As at', 'date', '')], [row('', 'text', 'x')], [row('A', 'text', '1'), row('a', 'text', '2')]]) {
    assert.ok(settingsFrom(bad).problem, JSON.stringify(bad));
  }
});

test('a step offers the settings there are and the one it has', () => {
  const state = { settings: [period], missing_settings: ['Branch'] };
  assert.deepEqual(settingNames(state, 'period'), ['Period', 'Branch']);
  assert.deepEqual(settingNames(state, 'Year'), ['Period', 'Branch', 'Year']);
  assert.deepEqual(settingNames(null), []);
});
