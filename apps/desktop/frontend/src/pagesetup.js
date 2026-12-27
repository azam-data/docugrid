// Layout > Page setup (Phase WP): changes the Master Page of the section the
// caret is in, for every section on it, or makes a new one from it for this
// section alone. The app core checks it and keeps it as one undo step.
import { dialog } from './calc.js';
import { h, show, toast } from './dom.js';
import { editorView, sectionHere, setDocument } from './editor.js';
import { callInOrder } from './ipc.js';
import { focusDocument, pagesText } from './pageedit.js';
import { formFields, heading, row, ticks } from './pageform.js';
import { copyName, formFromSetup, LINE_NUMBERS, LISTS, NUMBERINGS, ORIENTATIONS, PAPERS, roomText, setupFromForm, SIDES, textArea } from './pagesetupmodel.js';
import { askScope, lookIn } from './lookscope.js';
import { emit, setState, store } from './store.js';
import { changeTheme } from './themechange.js';
import { windowUnit } from './units.js';
import { unitName } from './unitsmodel.js';

/** The form for `values`: `node` to show, and `read` to get them back. */
function pageForm(values, place, newName) {
  const unit = windowUnit();
  const u = unitName(unit);
  const { inputs, pick, text, number, length, tick, read } = formFields('ps', values);
  const custom = row(length('width', `Width (${u})`), length('height', `Height (${u})`));
  const area = h('p', { class: 'muted', id: 'ps-area', role: 'status' });
  const left = length('left', 'Left');
  const right = length('right', 'Right');
  const node = h(
    'div',
    { class: 'page-setup' },
    row(
      pick('apply', 'Change', [
        ['page', `For ${place}`],
        ['new', 'A new master page, for this section only'],
      ]),
      text('name', 'Master page name'),
    ),
    heading('Paper'),
    row(pick('paper', 'Size', [...PAPERS, ['custom', 'Custom size']]), pick('orientation', 'Orientation', ORIENTATIONS)),
    custom,
    heading(`Margins (${u})`),
    row(length('top', 'Top'), length('bottom', 'Bottom'), left, right),
    row(length('binding', 'Binding margin, added'), pick('side', 'Bound at the', SIDES)),
    ticks(tick('mirror', 'Mirror the margins of facing pages, for printing on both sides')),
    area,
    heading('Headers and footers'),
    ticks(tick('first', 'Different on the first page of each section'), tick('even', 'Different on even pages')),
    h('p', { class: 'muted' }, 'To change one, double-click it on a page.'),
    heading('Page numbers'),
    row(pick('numbering', 'Style', NUMBERINGS), tick('restart', 'Start at 1 in each section')),
    heading('Line numbers'),
    row(pick('lines', 'Start at 1', LINE_NUMBERS), number('every', 'Show every')),
    h('p', { class: 'muted' }, 'In the margin beside the text, not in tables. A paragraph can leave them out in its Paragraph window.'),
    heading('At the start of the section'),
    ticks(tick('title', 'Report title, large'), LISTS.map(([id, label]) => tick(id, label))),
  );

  inputs.every.step = '1';
  const follow = () => {
    show(custom, inputs.paper.value === 'custom');
    show(inputs.every.parentNode, inputs.lines.value !== 'none');
    for (const [field, side, facing] of [[left, 'Left', 'Inside'], [right, 'Right', 'Outside']]) {
      field.firstChild.textContent = inputs.mirror.checked ? facing : side;
    }
    const { setup, error } = setupFromForm(read(), unit);
    const size = setup && textArea(setup);
    area.textContent = size ? `Room for text: ${roomText(size, unit)}.` : error;
  };
  node.addEventListener('input', follow);
  inputs.apply.addEventListener('change', () => {
    // A name the user typed stays.
    const [from, to] = inputs.apply.value === 'new' ? [values.name, newName] : [newName, values.name];
    if (inputs.name.value === from) inputs.name.value = to;
    follow();
  });
  follow();
  return { node, read };
}

/** The master page of the section the caret is in: the section, how the page
 * looks, all master pages' looks, and in words how many sections use it. */
export function setupTarget() {
  const section = pagesText.section() || sectionHere();
  const looks = (store.state && store.state.page_looks) || {};
  const look = section && looks[section.master_page];
  if (!look) {
    toast('This section’s master page is not in the report. Pick another one in the outline first.', 'error');
    return null;
  }
  let sections = 0;
  editorView().state.doc.forEach((s) => {
    if (s.attrs.master_page === section.master_page) sections += 1;
  });
  const used = sections === 1 ? 'the one section' : `all ${sections} sections`;
  // The documents of a file share its master pages.
  const place = `${used} on ${look.label}${store.state.documents > 1 ? ', in the file’s other documents too' : ''}`;
  return { section, look, looks, place };
}

/** Sends a `set_page_setup` request and shows the pages it made; false when
 * it was refused. */
export async function sendSetup(request) {
  const r = await callInOrder('set_page_setup', request);
  if (r.kind !== 'document') {
    toast(r.message || 'The page could not be changed.', 'error');
    return false;
  }
  setState(r.state);
  // The section is on another master page now.
  if (request.section) setDocument(r.document, true);
  emit('theme-changed');
  window.setTimeout(focusDocument, 0);
  return true;
}

/** Opens the Page setup window for the section the caret is in. */
export function openPageSetup() {
  const target = setupTarget();
  if (!target) return;
  const { section, look, looks, place } = target;
  const names = Object.values(looks).map((l) => l.label);
  const form = pageForm({ ...formFromSetup(look.setup), apply: 'page' }, place, copyName(look.label, names));
  dialog('Page setup', form.node, [], 'Apply', () => {
    const values = form.read();
    const { setup, error } = setupFromForm(values, windowUnit());
    if (error) {
      toast(error, 'error');
      return false;
    }
    const made = values.apply === 'new';
    return sendSetup({
      master_page: section.master_page,
      setup,
      new_name: made ? setup.label : null,
      section: made ? section.id : null,
    });
  });
}

/** Turns hyphenation of the report's long English words on or off. */
export async function toggleHyphenation(button) {
  const scope = await askScope(button);
  if (!scope) return;
  const on = !lookIn(scope).type_look.hyphenate;
  if (!(await changeTheme('set_hyphenation', { on, scope }, 'Hyphenation could not be changed.'))) return;
  toast(on ? `Long words are hyphenated now, in the whole ${scope === 'file' ? 'report' : 'document'}.` : 'Hyphenation is off: only justified text is hyphenated.');
  window.setTimeout(focusDocument, 0);
}
