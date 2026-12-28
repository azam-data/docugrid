// What a change to the look is for (Phase MD), without the page: the whole
// file or the open document alone. `state` is the app core's: `type_look`
// and `styles` are the look with the document's own changes on top,
// `own_look` has those changes, and `file_look` the look without them.
import { styleParts } from './ownstylesmodel.js';

/** Whether there is anything to choose: the file has more documents, or
 * its one document has changes of its own. */
export const sharesLook = (state) => state?.documents > 1 || Boolean(state?.own_look);

/** The look that `scope` ('file' or 'document') has now. */
export const lookOf = (state, scope) => (scope === 'file' && state.file_look) || state;

const TYPE_WORDS = {
  font: 'font',
  hyphenate: 'hyphenation',
  body_size_pt: 'text size',
  heading_size_pt: 'heading sizes',
  text_color: 'text colour',
  heading_color: 'heading colour',
  link_color: 'link colour',
  callout_fill: 'callout colour',
  number_headings: 'heading numbers',
};

/** What the open document changes of the report's look, in words. */
export const ownType = (state) => Object.keys(state?.own_look?.type ?? {}).map((k) => TYPE_WORDS[k]);

/** What it changes of the style `id`, in words. */
export const ownStyle = (state, id) => styleParts(state?.own_look?.styles?.[id]);

/** Where a window that changes something starts: with the document that has
 * changes of its own there, else with the file. */
export const firstScope = (own) => (own.length ? 'document' : 'file');

/** The line under the choice: what the document has of its own (`own`, in
 * words), and what that means for a change in `scope`. */
export function scopeNote(scope, own) {
  if (scope === 'file') return own.length ? `This document keeps its own ${own.join(', ')}.` : 'All documents of the file change, except where one has a look of its own.';
  return own.length ? `This document’s own: ${own.join(', ')}. The rest follows the file.` : 'Only what you change here is this document’s own. The rest follows the file.';
}

/** What the choice says for `scope`. */
export const scopeName = (state, scope) => (scope === 'file' ? `The whole file (${state.documents === 1 ? '1 document' : `${state.documents} documents`})` : `Only this document: ${state.document_name}`);

/** A form's values after going to another scope: those of that scope, with
 * what was changed in the form since it held `before`. */
export const carry = (now, before, next) => Object.fromEntries(Object.entries(next).map(([k, v]) => [k, Object.is(now[k], before[k]) ? v : now[k]]));
