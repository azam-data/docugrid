// Go to (Phase 13): what the text typed in its box can mean, a page or a
// heading. Pure functions, so they can be tested without a page.

/** The zeros of the digits people type: ours, Bangla's and Arabic's two. */
const ZEROS = [0x30, 0x9e6, 0x660, 0x6f0];

/** The page number in "12", "page 12", "p. 12" or "১২", or null. */
export function typedPage(text) {
  const digits = [...text.replace(/^\s*(page|p\.?|পৃষ্ঠা)\s*/iu, '').trim()].map((c) => {
    const zero = ZEROS.find((z) => c.codePointAt(0) >= z && c.codePointAt(0) < z + 10);
    return zero === undefined ? NaN : c.codePointAt(0) - zero;
  });
  if (!digits.length || digits.length > 6 || digits.some(Number.isNaN)) return null;
  return digits.reduce((n, d) => n * 10 + d, 0);
}

const plain = (text) => text.toLowerCase().normalize('NFC');

/**
 * The lines of Go to for `text`. `pages` is how many pages there are,
 * `numbers` the number each prints (a section can start again at 1, so a
 * number can be on several; [] when not known) and `headings` are `{ id,
 * line, page }`, `page` being the number printed on theirs.
 * A line goes to `page` (0-based) or to the block `block`.
 */
export function goToRows(text, { pages, numbers, headings }) {
  const words = plain(text).split(/\s+/).filter(Boolean);
  const found = headings
    .filter(({ line }) => words.every((w) => plain(line).includes(w)))
    .map(({ id, line, page }) => ({ label: line, detail: page ? `page ${page}` : '', block: id }));
  const n = typedPage(text);
  if (n === null) return found;
  const rows = numbers.flatMap((number, i) => (number === n && i !== n - 1 && i < pages ? [{ label: `Page ${n}`, detail: `as numbered, ${i + 1} of ${pages} from the start`, page: i }] : []));
  if (n >= 1 && n <= pages) {
    const prints = numbers[n - 1];
    const plainly = prints === undefined || prints === n;
    rows.push({ label: `Page ${n}`, detail: plainly ? `of ${pages}` : `of ${pages} from the start, numbered ${prints}`, page: n - 1 });
  }
  if (!rows.length) rows.push({ label: `Page ${n}`, why: pages === 1 ? 'The report has 1 page' : `The report has ${pages} pages` });
  return [...rows, ...found];
}
