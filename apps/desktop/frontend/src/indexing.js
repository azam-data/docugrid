// The index (Phase 11 part 8): the window that marks words for it, and the
// classic editor's view of it. The pages show it as printed, with the page
// numbers.
import { h, fill, toast } from './dom.js';
import { on } from './store.js';
import { call } from './ipc.js';
import { dialog } from './calc.js';
import { indexLines, termFromForm, termLabel } from './indexmodel.js';

const views = new Set(); // the lists shown in the classic editor
let timer = 0;

function refreshSoon() {
  if (!views.size) return;
  window.clearTimeout(timer);
  timer = window.setTimeout(async () => {
    const r = await call('index_terms');
    if (r.kind !== 'index_terms') return;
    const lines = indexLines(r.terms);
    for (const el of views) {
      fill(el, lines.length ? lines.map((l) => h('p', { class: l.sub ? 'index-line sub' : 'index-line' }, l.text)) : h('p', { class: 'muted' }, 'No terms are marked for the index yet.'));
    }
  }, 150);
}

on('state', refreshSoon);
on('document-loaded', refreshSoon);

/** The index in the classic editor: its terms, without page numbers. */
export function indexView(node) {
  const body = h('div', { class: 'index-lines' });
  const dom = h('div', { class: 'doc-block embed index-list', 'data-id': node.attrs.id, title: 'Index (the pages show the page numbers)' }, h('div', { class: 'embed-label' }, 'Index'), body);
  views.add(body);
  refreshSoon();
  return { dom, ignoreMutation: () => true, destroy: () => views.delete(body) };
}

/** The window to list `words` in the index; `now` is the term they are
 * listed under already, or null. `put(attrs, places)` marks them and the
 * other `places` they are at (the app core's `find`), or takes them out
 * when `attrs` is null, and gives how many it did. */
export function openIndexTerm(words, now, put) {
  const fields = [
    { id: 'term', label: 'Listed as', value: now?.term ?? [...words].slice(0, 100).join('') },
    { id: 'sub', label: 'And under that, as (optional)', value: now?.sub ?? '' },
    { id: 'all', label: `Do this wherever the text says “${words}”`, type: 'checkbox', value: false },
  ];
  if (now) fields.push({ id: 'out', label: 'Take it out of the index', type: 'checkbox', value: false });
  dialog(
    now ? 'Change index term' : 'Mark for index',
    'The words stay as they are. The index (References > Index) lists the term with its page numbers.',
    fields,
    now ? 'Change' : 'Mark',
    async (values) => {
      const made = values.out ? { attrs: null } : termFromForm(values);
      if (made.error) {
        toast(made.error, 'error');
        return false;
      }
      let places = [];
      if (values.all) {
        const r = await call('find', { text: words, match_case: false, whole_words: true });
        if (r.kind !== 'found') {
          toast(r.message || 'The report could not be searched.', 'error');
          return false;
        }
        places = r.matches.map((m) => m.at);
      }
      const n = put(made.attrs, places);
      const where = n > 1 ? ` in ${n} places` : '';
      toast(made.attrs ? `Marked for the index${where}: ${termLabel(made.attrs)}` : `Taken out of the index${where}.`);
      return true;
    },
  );
}
