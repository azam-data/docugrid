// Checking the writing (Phase 11 part 5): the parts that need no page,
// tested by themselves (tests/unit/proofmodel.test.mjs).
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

/** `issues` in the order of `blocks` (ids): F7 goes round the end of the
 * report, and the app core gives them in reading order. */
export function inOrderOf(blocks, issues) {
  const place = new Map(blocks.map((id, i) => [id, i]));
  return [...issues].sort((a, b) => place.get(a.at.block) - place.get(b.at.block));
}

/** Which issue of a block F7 goes to, by its index; -1 when the rest of the
 * report comes first. `spots` are the issues' editor positions (null for
 * one that is gone) and `keys` name them. `from` is where to go on, and
 * `lastKey` the issue F7 was at there, if any: a footnote's words can't take
 * the caret on the pages, and a caption can hold several issues at one
 * position. */
export function nextInBlock(spots, keys, from, lastKey) {
  const last = lastKey ? keys.indexOf(lastKey) : -1;
  if (last >= 0) return last + 1 < keys.length ? last + 1 : -1;
  return spots.findIndex((s) => s && s.from >= from);
}

const LANGUAGES = { en: 'American English', 'en-GB': 'British English', bn: 'Bangla', ar: 'Arabic' };

/** What to say when dictionaries (`missing`, language codes) are not there,
 * or the grammar check could not run (`grammar`); '' when all is well. */
export function missingNote(missing) {
  const names = missing.filter((l) => l !== 'grammar').map((l) => LANGUAGES[l] || l);
  const grammar = missing.includes('grammar') ? 'The grammar check could not run. Spelling is still checked.' : '';
  if (!names.length) return grammar;
  const last = names.pop();
  const list = names.length ? `${names.join(', ')} and ${last}` : last;
  const [is, dictionary] = names.length ? ['are', 'dictionaries are'] : ['is', 'dictionary is'];
  return `${list} spelling ${is} not checked: the ${dictionary} missing from DocuGrid's "dictionaries" folder, or damaged.`;
}

/** A grammar rule's name in words: "RepeatedWords" is "Repeated words". */
export function ruleLabel(rule) {
  const words = rule.replace(/([a-z0-9])([A-Z])/g, '$1 $2').replace(/([A-Z])([A-Z][a-z])/g, '$1 $2');
  return words.charAt(0) + words.slice(1).toLowerCase();
}

/** How the menu words a grammar fix. */
export const fixLabel = (text) => (text ? text : 'Take it out');

/** The words in the "My dictionary" box, one on each line. */
export function wordsFrom(text) {
  return text
    .split('\n')
    .map((w) => w.trim())
    .filter(Boolean);
}
