// Notes, cross-references and contents lists (Phase WP), without the
// window. Unit tested.

/** Stands for a live value, an equation or a link in a note's box. */
const ITEM = '\uFFFC';

/** The most characters a contents list's title has here. */
export const MAX_TITLE = 200;

/** One entry for each character of a note: the character and the inline it
 * is from. */
function characters(inlines) {
  return inlines.flatMap((from) => {
    if (from.type === 'text') return [...from.text].map((c) => ({ c, from }));
    return [{ c: from.type === 'line_break' ? '\n' : ITEM, from }];
  });
}

/** A note's text as its box shows it. */
export const noteText = (inlines) => characters(inlines || []).map(({ c }) => c).join('');

/** The note `inlines` with `text` in place of its own: what was not changed
 * keeps its look and its live values, and new words look like those before
 * them. */
export function editedNote(inlines, text) {
  const old = characters(inlines || []);
  const now = [...text.replace(/\r\n?/g, '\n').trim()];
  let start = 0;
  while (start < Math.min(old.length, now.length) && old[start].c === now[start]) start += 1;
  let end = 0;
  while (end < Math.min(old.length, now.length) - start && old[old.length - 1 - end].c === now[now.length - 1 - end]) end += 1;
  const marks = old.slice(0, start).findLast(({ from }) => from.type === 'text')?.from.marks;
  // Live values and such between two changes stay, in their order.
  const items = old.slice(start, old.length - end).filter(({ c }) => c === ITEM);
  const out = [];
  const add = ({ c, from }) => {
    if (from.type !== 'text') {
      out.push(from);
      return;
    }
    const last = out[out.length - 1];
    if (last?.type === 'text' && JSON.stringify(last.marks) === JSON.stringify(from.marks)) last.text += c;
    else out.push({ ...from, text: c });
  };
  const fresh = { type: 'text', ...(marks && { marks }) };
  old.slice(0, start).forEach(add);
  for (const c of now.slice(start, now.length - end)) {
    if (c !== ITEM) add({ c, from: c === '\n' ? { type: 'line_break' } : fresh });
    else if (items.length) add(items.shift());
  }
  old.slice(old.length - end).forEach(add);
  return out;
}

const KINDS = { table_ref: 'table', chart_ref: 'figure', image: 'figure', equation: 'equation', heading: 'heading' };

const cut = (s, max) => ([...s].length > max ? `${[...s].slice(0, max - 1).join('')}…` : s);

/** What a cross-reference can go to, in order: `{ id, kind, name, line }`,
 * from the report's blocks (`{ type, id, text, attrs }`, in the editor's own
 * names). `name` is what the reference says, `line` how the list shows it.
 * `look` is the state's `type_look`. */
export function crossRefTargets(blocks, look = {}) {
  const counts = { table: 0, figure: 0, equation: 0 };
  const numbers = [0, 0, 0, 0, 0, 0];
  const out = [];
  for (const { type, id, text, attrs } of blocks) {
    const kind = KINDS[type];
    if (kind === 'heading') {
      const level = attrs.level || 1;
      numbers[level - 1] += 1;
      numbers.fill(0, level);
      const number = numbers.slice(0, level).join('.');
      const name = look.number_headings ? `Section ${number}` : text;
      const words = look.number_headings ? `${number} ${text}` : text;
      if (id && text.trim()) out.push({ id, kind, name, line: `${'\u2003'.repeat(level - 1)}${cut(words, 90)}` });
    } else if (kind) {
      counts[kind] += 1;
      const n = counts[kind];
      const name = {
        table: `${look.table_supplement || 'Table'} ${n}`,
        figure: `${look.figure_supplement || 'Figure'} ${n}`,
        equation: look.number_equations === false ? 'equation' : `Equation ${n}`,
      }[kind];
      const about = kind === 'equation' ? attrs.latex : noteText(attrs.caption).replaceAll('\n', ' ') || attrs.table || attrs.alt || '';
      if (id) out.push({ id, kind, name, line: cut(about ? `${name}: ${about}` : name, 90) });
    }
  }
  return out;
}

/** What each contents list is called, in the order of the choice. */
export const LISTS = [
  ['headings', 'Contents (the headings)'],
  ['tables', 'List of tables'],
  ['figures', 'List of figures'],
];

const themeTitle = (list, look) => look?.[{ headings: 'contents_title', tables: 'tables_title', figures: 'figures_title' }[list]] ?? '';

/** The title a contents list shows. */
export const contentsTitle = ({ list, title }, look) => title ?? themeTitle(list, look);

/** A contents list's attributes from its window's `values`; a title that is
 * the theme's own is left out, so that it goes on following the theme. */
export function contentsFromForm({ list, title, levels }, look) {
  if ([...title].length > MAX_TITLE) return { error: `A title is ${MAX_TITLE} characters at most.` };
  const n = Number(levels);
  return {
    attrs: {
      list,
      title: title === themeTitle(list, look) ? null : title,
      levels: list === 'headings' && n !== 3 ? n : null,
    },
  };
}
