// Layout > Page setup (Phase WP): changes the Master Page of the section the
// caret is in, for every section on it, or makes a new one from it for this
// section alone. The app core checks it and keeps it as one undo step.
import { dialog } from './calc.js';
import { h, show, toast } from './dom.js';
import { editorView, sectionHere, setDocument } from './editor.js';
import { callInOrder } from './ipc.js';
import { focusDocument, pagesText } from './pageedit.js';
import { copyName, formFromSetup, LISTS, NUMBERINGS, ORIENTATIONS, PAPERS, setupFromForm, SIDES, textArea } from './pagesetupmodel.js';
import { emit, setState, store } from './store.js';

/** The form for `values`: `node` to show, and `read` to get them back. */
function pageForm(values, sections, newName) {
  const inputs = {};
  const field = (id, label, input) => {
    input.id = `ps-${id}`;
    inputs[id] = input;
    return h('label', { class: 'field' }, h('span', { class: 'panel-label' }, label), input);
  };
  const pick = (id, label, options) => {
    const select = h('select', null, options.map(([value, text]) => h('option', { value }, text)));
    const row = field(id, label, select);
    select.value = values[id];
    return row;
  };
  const text = (id, label) => field(id, label, h('input', { type: 'text', value: values[id], maxlength: '200' }));
  const mm = (id, label) => field(id, label, h('input', { type: 'number', step: 'any', value: values[id] }));
  const tick = (id, label) => {
    inputs[id] = h('input', { id: `ps-${id}`, type: 'checkbox', checked: values[id] });
    return h('label', { class: 'check-row' }, inputs[id], ' ', label);
  };
  const row = (...fields) => h('div', { class: 'ps-row' }, fields);
  const heading = (words) => h('div', { class: 'ps-heading' }, words);

  const used = sections === 1 ? 'the one section' : `all ${sections} sections`;
  const custom = row(mm('width', 'Width (mm)'), mm('height', 'Height (mm)'));
  const area = h('p', { class: 'muted', id: 'ps-area', role: 'status' });
  const left = mm('left', 'Left');
  const right = mm('right', 'Right');
  const node = h(
    'div',
    { class: 'page-setup' },
    row(
      pick('apply', 'Change', [
        ['page', `${values.name}, for ${used} on it`],
        ['new', 'A new master page, for this section only'],
      ]),
      text('name', 'Master page name'),
    ),
    heading('Paper'),
    row(pick('paper', 'Size', [...PAPERS, ['custom', 'Custom size']]), pick('orientation', 'Orientation', ORIENTATIONS)),
    custom,
    heading('Margins (mm)'),
    row(mm('top', 'Top'), mm('bottom', 'Bottom'), left, right),
    row(mm('binding', 'Binding margin, added'), pick('side', 'Bound at the', SIDES)),
    h('div', { class: 'ps-ticks' }, tick('mirror', 'Mirror the margins of facing pages, for printing on both sides')),
    area,
    heading('Headers and footers'),
    h('div', { class: 'ps-ticks' }, tick('first', 'Different on the first page of each section'), tick('even', 'Different on even pages')),
    h('p', { class: 'muted' }, 'To change one, double-click it on a page.'),
    heading('Page numbers'),
    row(pick('numbering', 'Style', NUMBERINGS), tick('restart', 'Start at 1 in each section')),
    heading('At the start of the section'),
    h('div', { class: 'ps-ticks' }, tick('title', 'Report title, large'), LISTS.map(([id, label]) => tick(id, label))),
  );

  const read = () =>
    Object.fromEntries(
      Object.entries(inputs).map(([id, input]) => {
        if (input.type === 'checkbox') return [id, input.checked];
        // An empty box is not 0.
        if (input.type === 'number') return [id, input.value.trim() === '' ? NaN : Number(input.value)];
        return [id, input.value];
      }),
    );
  const follow = () => {
    show(custom, inputs.paper.value === 'custom');
    for (const [field, side, facing] of [[left, 'Left', 'Inside'], [right, 'Right', 'Outside']]) {
      field.firstChild.textContent = inputs.mirror.checked ? facing : side;
    }
    const { setup, error } = setupFromForm(read());
    const size = setup && textArea(setup);
    area.textContent = size ? `Room for text: ${Math.round(size.width)} × ${Math.round(size.height)} mm.` : error;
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

/** Opens the Page setup window for the section the caret is in. */
export function openPageSetup() {
  const section = pagesText.section() || sectionHere();
  const looks = (store.state && store.state.page_looks) || {};
  const look = section && looks[section.master_page];
  if (!look) {
    toast('This section’s master page is not in the report. Pick another one in the outline first.', 'error');
    return;
  }
  let sections = 0;
  editorView().state.doc.forEach((s) => {
    if (s.attrs.master_page === section.master_page) sections += 1;
  });
  const names = Object.values(looks).map((l) => l.label);
  const form = pageForm({ ...formFromSetup(look.setup), apply: 'page' }, sections, copyName(look.label, names));
  dialog('Page setup', form.node, [], 'Apply', async () => {
    const values = form.read();
    const { setup, error } = setupFromForm(values);
    if (error) {
      toast(error, 'error');
      return false;
    }
    const made = values.apply === 'new';
    const r = await callInOrder('set_page_setup', {
      master_page: section.master_page,
      setup,
      new_name: made ? setup.label : null,
      section: made ? section.id : null,
    });
    if (r.kind !== 'document') {
      toast(r.message || 'The page could not be changed.', 'error');
      return false;
    }
    setState(r.state);
    // The section is on another master page now.
    if (made) setDocument(r.document, true);
    emit('theme-changed');
    window.setTimeout(focusDocument, 0);
    return true;
  });
}
