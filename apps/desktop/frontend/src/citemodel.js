// Citations (Phase 11 part 8): working out, kept apart from the screen so
// it can be unit tested. The app core makes the reference list and each
// source's short form ("Bangladesh Bank, 2023a" or "3"); this file writes a
// citation from it as the core does (`docugrid_ast::cite_label`).

export const KINDS = [
  ['report', 'Report or circular'],
  ['book', 'Book'],
  ['article', 'Article or chapter'],
  ['web', 'Web page'],
  ['law', 'Law or regulation'],
  ['other', 'Other'],
];

/** A citation as it stands in the text. */
export function citeLabel(style, short, pages) {
  const p = (pages || '').trim();
  const at = p ? `${/[-–,]/.test(p) ? 'pp.' : 'p.'} ${p}` : '';
  const inner = at ? `${short}, ${at}` : short;
  return style === 'numbered' ? `[${inner}]` : `(${inner})`;
}

const ID_RE = /^[A-Za-z0-9_-]{1,64}$/;

/** A key for a new source: the first author's family name and the year,
 * e.g. `rahman2021`, made unique among `ids`. */
export function suggestId(authors, title, year, ids) {
  const first = (authors[0] || title || 'source').split(',')[0];
  const base = (first.normalize('NFKD').replace(/[^A-Za-z0-9]/g, '').toLowerCase().slice(0, 40) || 'source') + (year || '');
  let id = base;
  for (let n = 2; ids.includes(id); n += 1) id = `${base}-${n}`;
  return id;
}

/** The form's values as a source, or `{ error }`. `ids` are the keys
 * other sources use; `id` is kept when changing one. */
export function sourceFromForm(values, ids, id = null) {
  const authors = (values.authors || '')
    .split('\n')
    .map((a) => a.trim())
    .filter(Boolean);
  const title = (values.title || '').trim();
  if (!title) return { error: 'A source needs a title.' };
  if (authors.length > 100) return { error: 'A source has at most 100 authors.' };
  const yearText = String(values.year ?? '').trim();
  let year = null;
  if (yearText) {
    year = Number(yearText);
    if (!Number.isInteger(year) || year < 1 || year > 9999) return { error: 'The year is a number such as 2023, or left empty.' };
  }
  const url = (values.url || '').trim();
  if (url && !/^https:\/\/[^\s"<>\\]+$/.test(url)) return { error: 'The address must start with https://' };
  const key = id || (values.id || '').trim() || suggestId(authors, title, year, ids);
  if (!ID_RE.test(key)) return { error: 'The key is 1 to 64 letters, digits, - or _.' };
  if (!id && ids.includes(key)) return { error: `Another source has the key ${key}.` };
  const source = { id: key, kind: values.kind || 'report', title };
  if (authors.length) source.authors = authors;
  if (year !== null) source.year = year;
  for (const name of ['container', 'publisher']) {
    const v = (values[name] || '').trim();
    if (v) source[name] = v;
  }
  if (url) source.url = url;
  return { source };
}

/** One line for a source in a list: its short form and title. */
export function sourceLine(view) {
  return `${view.short} — ${view.source.title}`;
}
