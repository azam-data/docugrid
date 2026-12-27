// The document's settings as the window and the step forms have them. No DOM.

/** What a setting can hold, as the window names it. */
export const SETTING_TYPES = { text: 'Text', number: 'Number', date: 'Date' };

/** A setting's name as a live value or a Calc formula reads it. */
export const settingReference = (name) => `Settings[${name}]`;

/** Whether two lists of settings are the same. */
export const sameSettings = (a, b) => JSON.stringify(a || []) === JSON.stringify(b || []);

/** The window's rows: the settings there are, then those that something reads
 * and this document hasn't, still empty. */
export function settingRows(settings, missing) {
  return [
    ...settings.map((s) => ({ name: s.name, type: s.value.type, text: String(s.value.value), missing: false })),
    ...missing.map((name) => ({ name, type: 'text', text: '', missing: true })),
  ];
}

/** The settings that the window's `rows` say, or what is wrong with them.
 * Rows without a name, and missing ones left empty, are not there. */
export function settingsFrom(rows) {
  const settings = [];
  for (const row of rows) {
    const name = row.name.trim();
    const text = row.text.trim();
    if (!name && !text) continue;
    if (row.missing && !text) continue;
    if (!name) return { problem: `Give the setting with the value ${text} a name.` };
    if (settings.some((s) => s.name.toLowerCase() === name.toLowerCase())) return { problem: `Two settings are named ${name}.` };
    let value = text;
    if (row.type === 'number') {
      value = Number(text.replaceAll(',', ''));
      if (!text || !Number.isFinite(value)) return { problem: `${name} needs a number, such as 1250.5.` };
    }
    if (row.type === 'date' && !/^\d{4}-\d{2}-\d{2}$/.test(text)) return { problem: `Pick a date for ${name}.` };
    settings.push({ name, value: { type: row.type, value } });
  }
  return { settings };
}

/** The names a step can read: this document's settings, the missing ones and
 * `used`, which a step has already. */
export function settingNames(state, used = '') {
  const names = [...(state?.settings || []).map((s) => s.name), ...(state?.missing_settings || [])];
  if (used && !names.some((n) => n.toLowerCase() === used.toLowerCase())) names.push(used);
  return names;
}
