// What the Publish workspace exports (Phase MD), without the page: the open
// document, a group of the file's documents as one file, or a mail merge.
// `groups` is the list the app core answers `documents` with.

/** The choice that means the open document: no group can be called this. */
export const THIS_DOCUMENT = '';

/** The choice that means a mail merge: no group can be called this either. */
export const MAIL_MERGE = ' ';

/** What there is to choose, as [value, label]: groups with documents only,
 * and a mail merge when there are `tables`. */
export function exportChoices(groups, tables = false) {
  const filled = groups.filter((g) => g.documents.length);
  const count = (n) => (n === 1 ? '1 document' : `${n} documents`);
  return [
    [THIS_DOCUMENT, 'The open document'],
    ...(tables ? [[MAIL_MERGE, 'A copy for each row of a table (mail merge)']] : []),
    ...filled.map((g) => [g.name, `${g.name} (${count(g.documents.length)})`]),
  ];
}

/** The choice to keep when the list of `choices` changes: the one made, if it
 * is still there. */
export const keptChoice = (choices, choice) => (choices.some(([value]) => value === choice) ? choice : THIS_DOCUMENT);

/** Whether a choice is a group. */
export const isGroupChoice = (choice) => choice !== THIS_DOCUMENT && choice !== MAIL_MERGE;

/** The `group` of an export request; none for anything else. */
export function groupRequest({ name, title, runOn, cover, contents }) {
  if (!isGroupChoice(name)) return undefined;
  return { name, title: title.trim() || null, numbers: runOn ? 'run_on' : 'restart', cover, contents };
}

/** What the page numbers in the group's contents list are. */
export const contentsNote = (runOn) =>
  runOn
    ? 'It lists the documents and their main headings.'
    : 'It lists the documents, with the pages counted from the first page of the PDF. A Word file has links in place of page numbers.';

/** What to say when the pages went to the printer. */
export const printedLine = (sheets, printer) => `Sent ${sheets === 1 ? '1 page' : `${sheets} pages`} to ${printer}. The printer’s own window shows how it goes.`;
