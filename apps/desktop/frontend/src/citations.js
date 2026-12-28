// Citations and the reference list (Phase 11 part 8). The sources are kept
// in the report by the app core (`save_source`, `remove_source`,
// `set_citation_style`, so Undo works), which also writes the reference
// list and each source's short form; the pages show them as printed. This
// file has the classic editor's views and the windows.
import { $, h, fill, toast } from './dom.js';
import { on, absorb } from './store.js';
import { call, callInOrder } from './ipc.js';
import { dialog } from './calc.js';
import { KINDS, citeLabel, sourceFromForm, sourceLine } from './citemodel.js';

/** The last answer of `citations`: { style, sources, list, list_all }. */
let known = { style: 'author_date', sources: [], list: [], list_all: [] };
const cites = new Set(); // { attrs, el } of the citations in the editor
const lists = new Set(); // { all, el } of the reference lists
let timer = 0;
let asked = 0;

/** Asks the app core again, soon. */
function refreshSoon() {
  if (!cites.size && !lists.size) return;
  window.clearTimeout(timer);
  timer = window.setTimeout(refresh, 150);
}

export async function refresh() {
  asked += 1;
  const mine = asked;
  const r = await call('citations');
  if (r.kind !== 'citations' || mine !== asked) return known;
  known = r;
  cites.forEach(paintCite);
  lists.forEach(paintList);
  return known;
}

on('state', refreshSoon);
on('document-loaded', refreshSoon);

function paintCite(v) {
  const s = known.sources.find((x) => x.source.id === v.attrs.source);
  v.el.classList.toggle('broken', !s);
  v.el.textContent = s ? citeLabel(known.style, s.short, v.attrs.pages) : `[${v.attrs.source}?]`;
  v.el.title = s ? `${s.source.title} (click to change)` : 'This source is not in the report (click to change)';
}

function paintList(v) {
  const entries = v.all ? known.list_all : known.list;
  fill(v.el, entries.length ? entries.map((e) => h('p', { class: 'ref-entry' }, e)) : h('p', { class: 'muted' }, 'No sources are cited yet.'));
}

/** A citation's element in the classic editor; `edit` runs on a click. */
export function citationView(attrs, edit) {
  const v = { attrs, el: h('span', { class: 'citation' }) };
  cites.add(v);
  paintCite(v);
  refreshSoon();
  v.el.addEventListener('mousedown', (e) => {
    e.preventDefault();
    edit();
  });
  return { dom: v.el, ignoreMutation: () => true, destroy: () => cites.delete(v) };
}

/** A reference list in the classic editor; `edit` runs on a click. */
export function bibliographyView(node, edit) {
  const body = h('div', { class: 'ref-list' });
  const dom = h('div', { class: 'doc-block embed bibliography', 'data-id': node.attrs.id, title: 'Reference list (click to change)' }, h('div', { class: 'embed-label' }, 'References'), body);
  const v = { all: node.attrs.all, el: body };
  lists.add(v);
  paintList(v);
  refreshSoon();
  dom.addEventListener('mousedown', (e) => {
    e.preventDefault();
    edit();
  });
  return { dom, ignoreMutation: () => true, destroy: () => lists.delete(v) };
}

/** Changes the sources, as one undo step; true when it was done. */
async function editSources(label, commands) {
  const r = await callInOrder('edit', { label, commands });
  if (r.kind === 'error') {
    toast(r.message, 'error');
    return false;
  }
  absorb(r);
  await refresh();
  return true;
}

/** The window to add a source, or change `view`'s; `done` gets its id. */
export function editSource(view, done = () => {}) {
  const s = view?.source || { kind: 'report', title: '', authors: [] };
  const ids = known.sources.map((x) => x.source.id);
  const fields = [
    { id: 'kind', label: 'Kind', type: 'select', value: s.kind || 'report', options: KINDS },
    { id: 'authors', label: 'Authors, one a line (people as Family, Given)', type: 'textarea', value: (s.authors || []).join('\n') },
    { id: 'title', label: 'Title', value: s.title },
    { id: 'year', label: 'Year', value: s.year ?? '' },
    { id: 'container', label: 'Journal, book or website it is in', value: s.container || '' },
    { id: 'publisher', label: 'Publisher', value: s.publisher || '' },
    { id: 'url', label: 'Address (https://)', value: s.url || '' },
  ];
  if (!view) fields.push({ id: 'id', label: 'Key (made from the author and year when left empty)', value: '' });
  dialog(view ? 'Change source' : 'New source', view ? `Cited ${view.uses} times.` : 'A work the report cites.', fields, view ? 'Change' : 'Add', async (values) => {
    const made = sourceFromForm(values, ids, view?.source.id);
    if (made.error) {
      toast(made.error, 'error');
      return false;
    }
    if (!(await editSources(view ? 'Change source' : 'Add source', [{ op: 'save_source', source: made.source }]))) return false;
    window.setTimeout(() => done(made.source.id), 0);
    return true;
  });
}

/** References > Citation, or a click on one: `attrs` to change one, `put`
 * gets the attributes of the citation to put in. `change` is whether it
 * is there already. */
export async function openCitation(attrs, put, change = Boolean(attrs)) {
  await refresh();
  if (!known.sources.length) {
    editSource(null, (id) => openCitation({ source: id, pages: attrs?.pages ?? null }, put, change));
    return;
  }
  const options = known.sources.map((v) => [v.source.id, sourceLine(v)]);
  const first = attrs?.source && known.sources.some((v) => v.source.id === attrs.source) ? attrs.source : known.sources[0].source.id;
  const add = h('button', { class: 'btn-subtle', type: 'button' }, 'New source…');
  add.onclick = () => editSource(null, (id) => openCitation({ source: id, pages: $('cd-pages')?.value || null }, put, change));
  dialog(
    change ? 'Change citation' : 'Citation',
    h('div', null, h('p', null, 'Cites a work. The reference list (References > Reference list) lists the works cited.'), add),
    [
      { id: 'source', label: 'Source', type: 'select', value: first, options },
      { id: 'pages', label: 'Pages (optional), such as 12 or 12-14', value: attrs?.pages || '' },
    ],
    change ? 'Change' : 'Insert',
    (values) => {
      const pages = values.pages.trim();
      if ([...pages].length > 40) {
        toast('The pages are 40 characters at most.', 'error');
        return false;
      }
      put({ source: values.source, pages: pages || null });
      return true;
    },
  );
}

/** A click on a reference list: whether it lists every source. */
export function openBibliography(attrs, change) {
  dialog(
    'Reference list',
    'Made from the report’s sources. References > Sources adds and changes them.',
    [{ id: 'all', label: 'List every source, not only those cited', type: 'checkbox', value: attrs.all }],
    'Change',
    (values) => {
      change({ all: values.all });
      return true;
    },
  );
}

/** References > Sources: the works the report cites and the citation style. */
export async function openSources() {
  await refresh();
  const rows = known.sources.map((v) => {
    const change = h('button', { class: 'btn-subtle', type: 'button' }, 'Change');
    change.onclick = () => editSource(v, () => openSources());
    const drop = h('button', { class: 'btn-subtle', type: 'button' }, 'Delete');
    drop.onclick = async () => {
      if (v.uses) {
        toast(`The report cites ${v.source.id} ${v.uses} times. Delete those citations first.`, 'error');
        return;
      }
      if (await editSources('Delete source', [{ op: 'remove_source', source: v.source.id }])) openSources();
    };
    return h('div', { class: 'source-row' }, h('span', { class: 'source-line' }, sourceLine(v), h('span', { class: 'muted' }, v.uses ? ` · cited ${v.uses}×` : ' · not cited')), change, drop);
  });
  const add = h('button', { class: 'btn-subtle', type: 'button' }, 'New source…');
  add.onclick = () => editSource(null, () => openSources());
  dialog(
    'Sources',
    h('div', null, h('div', { class: 'source-list' }, rows.length ? rows : h('p', { class: 'muted' }, 'No sources yet.')), add),
    [
      {
        id: 'style',
        label: 'Citation style',
        type: 'select',
        value: known.style,
        options: [
          ['author_date', 'Author and year: (Bangladesh Bank, 2023, p. 4)'],
          ['numbered', 'Numbered: [3, p. 4]'],
        ],
      },
    ],
    'Done',
    async (values) => (values.style === known.style ? true : editSources('Citation style', [{ op: 'set_citation_style', style: values.style }])),
  );
}
