// Mail merge (Phase MD) without the page: what the Publish panel says about a
// table's columns, as the app core answers `mail_merge_table`, and what it
// asks for.

const list = (names) => names.join(', ');

/** What the columns do: the settings they fill, and those with no setting
 * yet, which could be one. */
export function columnsLines(columns) {
  const filled = columns.filter((c) => c.fills).map((c) => c.name);
  const missing = columns.filter((c) => !c.fills && c.setting).map((c) => c.name);
  return {
    filled: filled.length ? `Each copy has its own: ${list(filled)}.` : 'No setting of this document has the name of a column yet, so all the copies would be the same.',
    missing: missing.length ? `Not a setting of this document: ${list(missing)}.` : '',
  };
}

/** The document's settings with one for each column that fills none, holding
 * the first row's value. */
export const withColumns = (settings, columns) => [...settings, ...columns.filter((c) => !c.fills && c.setting).map((c) => c.setting)];

/** The `merge` of an export or print request. */
export const mergeRequest = ({ table, nameBy, oneFile }) => ({ table, name_by: nameBy || null, one_file: oneFile });

/** What to say when a file for each row was saved. */
export const savedFilesLine = (names) => (names.length === 1 ? `Saved 1 file: ${names[0]}.` : `Saved ${names.length} files, from ${names[0]} to ${names.at(-1)}.`);
