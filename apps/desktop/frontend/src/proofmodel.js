// Checking the writing (Phase 11 part 5): the parts that need no page,
// tested by themselves (tests/unit/proofmodel.test.mjs).
import { firstFrom, stepFrom } from './findmodel.js';

/** How far beside its underline (points) a right-click still means a word. */
const NEAR = 2;

/** The issue under `point` (`{ page, x, y }` in points), or null. `marks`
 * are the pages' boxes, each with its issue's index as `mark`. */
export function issueUnder(issues, marks, point) {
  const hit = marks.find(
    ({ at }) => at.page === point.page && point.x >= at.left - NEAR && point.x <= at.right + NEAR && point.y >= at.top - NEAR && point.y <= at.bottom + NEAR,
  );
  return hit ? issues[hit.mark] : null;
}

/** Whether the issue is about the word being typed: letters were just typed
 * at `caret` (a text place, or null), right at the word's end. It is
 * marked once the caret goes on. */
export function isBeingTyped({ at }, caret) {
  return (
    Boolean(caret) &&
    at.footnote === undefined &&
    at.block === caret.block &&
    at.end === caret.offset &&
    JSON.stringify(at.slot) === JSON.stringify(caret.slot)
  );
}

/** Which issue F7 goes to, by its index. `spots` are the issues' editor
 * positions (null for one that is gone) and `keys` name them; `last` is
 * where F7 went before, `{ key, spot, caret }`. While the caret is still
 * where that left it, the search goes on from there: a footnote's words
 * can't take the caret on the pages, and a caption can hold several
 * issues at one position. */
export function nextIssueIndex(spots, keys, caret, last) {
  const goesOn = Boolean(last) && last.caret === caret;
  const before = goesOn ? keys.indexOf(last.key) : -1;
  return before >= 0 ? stepFrom(before, spots.length, false) : firstFrom(spots, goesOn ? last.spot : caret);
}

const LANGUAGES = { en: 'English', bn: 'Bangla', ar: 'Arabic' };

/** What to say when dictionaries (`missing`, language codes) are not there;
 * '' when none is missing. */
export function missingNote(missing) {
  if (!missing.length) return '';
  const names = missing.map((l) => LANGUAGES[l] || l);
  const last = names.pop();
  const list = names.length ? `${names.join(', ')} and ${last}` : last;
  const [is, dictionary] = names.length ? ['are', 'dictionaries are'] : ['is', 'dictionary is'];
  return `${list} spelling ${is} not checked: the ${dictionary} missing from DocuGrid's "dictionaries" folder, or damaged.`;
}

/** The words in the "My dictionary" box, one on each line. */
export function wordsFrom(text) {
  return text
    .split('\n')
    .map((w) => w.trim())
    .filter(Boolean);
}
