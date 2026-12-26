// What the pages say about tracked changes (Phase TC); no page needed.
import { said } from './commentsmodel.js';

const DID = { inserted: 'Added', deleted: 'Taken out', formatted: 'Formatted' };
const LABELS = { page_break: 'Page break', column_break: 'Column break' };

/** What is written on a break. */
export const signLabel = (kind) => LABELS[kind];

/** `change` (`{ kind, author, at }`) in words. */
export const changeSaid = ({ kind, author, at }, now) => `${DID[kind]} by ${author}, ${said(at, now)}`;

/** The author whose colour the bar beside `changes` has: null when they are
 * several people's. */
export function barColor(changes) {
  const [first] = changes;
  return first && changes.every((c) => c.author === first.author) ? first.author : null;
}
