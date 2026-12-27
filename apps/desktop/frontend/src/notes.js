// Footnotes, endnotes, cross-references and contents lists (Phase WP): the
// windows, and the classic editor's views. The pages show them as printed.
import { h, toast } from './dom.js';
import { absorb, on, store } from './store.js';
import { callInOrder } from './ipc.js';
import { dialog } from './calc.js';
import { contentsFromForm, contentsTitle, crossRefTargets, editedNote, LISTS, noteText } from './notesmodel.js';

const look = () => store.state?.type_look;

/** The window for a note's text: `attrs` is the note's, `put(attrs)` gets the
 * changed ones. With `change`, the note is in the report already. */
export function openNote(attrs, put, change = true) {
  const endnote = Boolean(attrs.endnote);
  const name = endnote ? 'endnote' : 'footnote';
  const at = store.state?.endnotes_at || 'report';
  const fields = [{ id: 'text', label: 'Text', type: 'textarea', value: noteText(attrs.inlines) }];
  if (change) {
    const options = [['foot', 'At the foot of its page (footnote)'], ['end', 'With the endnotes']];
    fields.push({ id: 'place', label: 'Printed', type: 'select', value: endnote ? 'end' : 'foot', options });
  }
  if (endnote) {
    const options = [['report', 'At the end of the report'], ['section', 'At the end of their section']];
    fields.push({ id: 'at', label: 'All endnotes are printed', type: 'select', value: at, options });
  }
  const intro = change ? 'To take the note out, delete its number in the text.' : `The number goes in at the cursor, numbered with the other ${name}s.`;
  dialog(change ? `Change ${name}` : name === 'endnote' ? 'Endnote' : 'Footnote', intro, fields, change ? 'Change' : 'Insert', async (values) => {
    const inlines = editedNote(attrs.inlines, values.text);
    if (!inlines.length) {
      toast('Type the note’s text first.', 'error');
      return false;
    }
    put({ inlines, endnote: change ? values.place === 'end' : endnote });
    if (values.at && values.at !== at) await setEndnotePlace(values.at);
    return true;
  });
}

async function setEndnotePlace(at) {
  const r = await callInOrder('edit', { label: 'Place of endnotes', commands: [{ op: 'set_endnote_place', at }] });
  if (r.kind === 'error') toast(r.message, 'error');
  else absorb(r);
}

const GROUPS = [['heading', 'Headings'], ['table', 'Tables'], ['figure', 'Figures'], ['equation', 'Equations']];

/** The window to pick what a cross-reference goes to: one of the report's
 * `blocks` (see `crossRefTargets`). `target` is where it goes now, if it is
 * in the report already; `put({ target })` gets the choice. */
export function openCrossRef(blocks, target, put) {
  const all = crossRefTargets(blocks, look());
  if (!all.length) {
    toast('There is no heading, table, figure or equation to refer to yet.');
    return;
  }
  const kind = h('select', { id: 'cr-kind' });
  const list = h('select', { id: 'cr-target', size: 10 });
  const there = GROUPS.filter(([k]) => all.some((t) => t.kind === k));
  kind.append(...there.map(([value, label]) => h('option', { value }, label)));
  const draw = () => {
    const mine = all.filter((t) => t.kind === kind.value);
    list.replaceChildren(...mine.map((t) => h('option', { value: t.id }, t.line)));
    list.value = mine.some((t) => t.id === target) ? target : mine[0].id;
  };
  kind.value = all.find((t) => t.id === target)?.kind ?? there[0][0];
  kind.onchange = draw;
  draw();
  const body = h(
    'div',
    null,
    h('p', null, 'The text says its number or title, which follows when it changes. In the PDF it is a link.'),
    h('label', { class: 'field' }, h('span', { class: 'panel-label' }, 'Refer to'), kind),
    h('label', { class: 'field' }, h('span', { class: 'panel-label' }, 'Which one'), list),
  );
  dialog(target ? 'Change cross-reference' : 'Cross-reference', body, [], target ? 'Change' : 'Insert', () => {
    put({ target: list.value });
    return true;
  });
}

/** The window for a contents list. With `change`, it is in the report
 * already; `put(attrs)` gets what it lists, its title and levels. */
export function openContents(attrs, put, change = true) {
  const fields = [
    { id: 'list', label: 'List', type: 'select', value: attrs.list, options: LISTS },
    { id: 'title', label: 'Title (empty for none)', value: contentsTitle(attrs, look()) },
    { id: 'levels', label: 'Headings listed', type: 'select', value: String(attrs.levels || 3), options: [['1', 'Heading 1 only'], ['2', 'Headings 1 and 2'], ['3', 'Headings 1 to 3'], ['4', 'Headings 1 to 4'], ['5', 'Headings 1 to 5'], ['6', 'All headings']] },
  ];
  dialog(change ? 'Change contents list' : 'Contents list', 'Goes in after this paragraph. The pages fill it in and keep its page numbers right.', fields, change ? 'Change' : 'Insert', (values) => {
    const made = contentsFromForm(values, look());
    if (made.error) {
      toast(made.error, 'error');
      return false;
    }
    put(made.attrs);
    return true;
  });
  const [list, title, levels] = ['list', 'title', 'levels'].map((id) => document.getElementById(`cd-${id}`));
  // Another list has another title of its own, unless one was typed.
  let own = contentsTitle({ list: list.value }, look());
  const pick = () => {
    const next = contentsTitle({ list: list.value }, look());
    if (title.value === own) title.value = next;
    own = next;
    levels.disabled = list.value !== 'headings';
  };
  list.addEventListener('change', pick);
  pick();
}

// ------------------------------------------------------- the classic editor

/** A note's mark: a sign, as only the pages know its number. */
export function noteView(node, edit) {
  const { endnote, inlines } = node.attrs;
  const name = endnote ? 'Endnote' : 'Footnote';
  const el = h('sup', { class: 'footnote-mark', title: `${name}: ${noteText(inlines)}` }, endnote ? '‡' : '†');
  el.addEventListener('mousedown', (e) => {
    e.preventDefault();
    edit();
  });
  return { dom: el };
}

const refs = new Set(); // { target, el } of the cross-references in the editor
let blocksNow = () => [];
let timer = 0;

/** Writes what each cross-reference says, soon. */
function refreshSoon() {
  if (!refs.size) return;
  window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    const names = new Map(crossRefTargets(blocksNow(), look()).map((t) => [t.id, t.name]));
    for (const { target, el } of refs) {
      el.textContent = names.get(target) ?? 'missing reference';
      el.classList.toggle('broken', !names.has(target));
      el.title = names.has(target) ? 'Cross-reference (click to change)' : 'What this referred to is gone (click to pick another)';
    }
  }, 150);
}

on('state', refreshSoon);
on('document-loaded', refreshSoon);

/** A cross-reference; `blocks()` gives the report's blocks. */
export function crossRefView(node, blocks, edit) {
  const v = { target: node.attrs.target, el: h('span', { class: 'cross-ref' }, '…') };
  blocksNow = blocks;
  refs.add(v);
  refreshSoon();
  v.el.addEventListener('mousedown', (e) => {
    e.preventDefault();
    edit();
  });
  return { dom: v.el, ignoreMutation: () => true, destroy: () => refs.delete(v) };
}

export function contentsView(node, edit) {
  const { attrs } = node;
  const label = LISTS.find(([list]) => list === attrs.list)[1];
  const dom = h(
    'div',
    { class: 'doc-block embed contents-list', 'data-id': attrs.id, title: 'Contents list (click to change)' },
    h('div', { class: 'embed-label' }, attrs.levels ? `${label}, down to Heading ${attrs.levels}` : label),
    h('p', null, contentsTitle(attrs, look()) || 'No title'),
    h('p', { class: 'muted' }, 'The pages show the list with its page numbers.'),
  );
  dom.addEventListener('mousedown', (e) => {
    e.preventDefault();
    edit();
  });
  return { dom, ignoreMutation: () => true };
}
