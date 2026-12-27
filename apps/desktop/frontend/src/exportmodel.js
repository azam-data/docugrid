// What the Publish workspace exports (Phase MD), without the page: the open
// document, or a group of the file's documents as one file.
// `groups` is the list the app core answers `documents` with.

/** The choice that means the open document: no group can be called this. */
export const THIS_DOCUMENT = '';

/** What there is to choose, as [value, label]: groups with documents only. */
export function exportChoices(groups) {
  const filled = groups.filter((g) => g.documents.length);
  const count = (n) => (n === 1 ? '1 document' : `${n} documents`);
  return [[THIS_DOCUMENT, 'The open document'], ...filled.map((g) => [g.name, `${g.name} (${count(g.documents.length)})`])];
}

/** The choice to keep when the list changes: the one made, if it is still
 * there. */
export const keptChoice = (groups, choice) => (exportChoices(groups).some(([value]) => value === choice) ? choice : THIS_DOCUMENT);

/** The `group` of an export request; none for the open document. */
export function groupRequest({ name, title, runOn, cover, contents }) {
  if (name === THIS_DOCUMENT) return undefined;
  return { name, title: title.trim() || null, numbers: runOn ? 'run_on' : 'restart', cover, contents };
}

/** What the page numbers in the group's contents list are. */
export const contentsNote = (runOn) =>
  runOn
    ? 'It lists the documents and their main headings.'
    : 'It lists the documents, with the pages counted from the first page of the PDF. A Word file has links in place of page numbers.';

/** What to say when the pages went to the printer. */
export const printedLine = (sheets, printer) => `Sent ${sheets === 1 ? '1 page' : `${sheets} pages`} to ${printer}. The printer’s own window shows how it goes.`;
