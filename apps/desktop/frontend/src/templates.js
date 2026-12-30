// New from template (part 6-6; the list with previews, Phase 12): pick one of
// the templates beside the program, or a template file, fill in its fields and
// make the report, or a document of the open file (Phase MD). The app core
// reads and checks the templates; here one is a name and an id.
import { $, closeModal, fill, h, openModal, show, svgUrl, toast } from './dom.js';
import { call, callInOrder } from './ipc.js';
import { emit } from './store.js';

const MODAL = 'modal-template';

const picker = {
  /** The pictures shown, to let go of when the window closes. */
  urls: [],
  /** Counts the lists shown: pictures for an earlier one are dropped. */
  shown: 0,
  /** The group of the open file that the document goes to; null for a new
   * report. */
  group: null,
  /** Shows what was made. */
  made: null,
};

const showReport = (r) => emit('open-answer', r);

/** What the window shows: the list, a template's fields, or what is wrong
 * with one. */
function showView(view, title, description) {
  $('tpl-title').textContent = title;
  $('tpl-description').textContent = description;
  $('tpl-error').textContent = '';
  $('tpl-make').textContent = picker.group === null ? 'Make document' : 'Add to this file';
  show($('tpl-shared'), picker.group !== null && view !== 'problems');
  $(MODAL).firstElementChild.classList.toggle('tpl-wide', view === 'list');
  for (const v of ['list', 'fields', 'problems']) show($(`tpl-${v}`), v === view);
  show($('tpl-browse'), view === 'list');
  show($('tpl-back'), view !== 'list');
  show($('tpl-make'), view === 'fields');
}

function dropPictures() {
  picker.shown += 1;
  for (const url of picker.urls) URL.revokeObjectURL(url);
  picker.urls = [];
}

function close() {
  dropPictures();
  closeModal(MODAL);
}

/** Draws each template's first page, one after the other. */
async function drawPictures(cards) {
  const list = picker.shown;
  for (const { id, page } of cards) {
    const r = await call('template_preview', { id });
    if (picker.shown !== list) return;
    if (r.kind === 'preview' && r.pages.length) {
      const url = svgUrl(r.pages[0]);
      picker.urls.push(url);
      fill(page, h('img', { src: url, alt: '' }));
    } else {
      fill(page, h('span', { class: 'tpl-no-page' }, r.kind === 'template_problems' ? 'Has mistakes: click to see them' : 'No preview'));
    }
  }
}

/** Opens the window: for a new report, after main.js has asked about unsaved
 * changes, or for a document in `group` of the open file, which `made`
 * then shows. */
export function openTemplates(group = null, made = showReport, discard = false) {
  picker.group = group;
  picker.discard = discard;
  picker.made = made;
  return showList();
}

/** The list of templates. */
async function showList() {
  const r = await call('templates');
  if (r.kind !== 'templates') {
    toast(r.message, 'error');
    return;
  }
  dropPictures();
  const cards = r.templates.map((t) => {
    const page = h('span', { class: 'tpl-page', 'aria-hidden': 'true' });
    const card = h(
      'button',
      { class: 'tpl-card', type: 'button', title: t.description, 'data-template': t.id, onclick: () => pick(t.id) },
      page,
      h('span', { class: 'tpl-name', dir: 'auto' }, t.name),
      h('span', { class: 'tpl-about', dir: 'auto' }, t.description),
    );
    return { id: t.id, page, card };
  });
  showView(
    'list',
    picker.group === null ? 'New from template' : `New document in “${picker.group}”`,
    cards.length
      ? 'Pick a template. To add your own to this list, put its folder in the templates folder beside DocuGrid.'
      : 'There are no templates in the templates folder beside DocuGrid. You can open a template file from anywhere else.',
  );
  fill($('tpl-list'), cards.map((c) => c.card));
  openModal(MODAL);
  (cards.length ? cards[0].card : $('tpl-browse')).focus();
  drawPictures(cards);
}

/** Checks a template, a listed one or a file to choose, and asks for its
 * fields. */
async function pick(id) {
  const r = await callInOrder('template_open', id ? { id } : {});
  if (r.kind === 'template_fields') askFields(r);
  else if (r.kind === 'template_problems') showProblems(r);
  else if (r.kind === 'error') $('tpl-error').textContent = r.message;
}

/** Shows why a report can't be made from the template. */
function showProblems(r) {
  showView(
    'problems',
    `${r.file_name}: fix these first`,
    'DocuGrid could not make a document from this template. Fix each problem in the template file (or paste this list to the AI model that wrote it), then try again.',
  );
  fill($('tpl-problems'), r.problems.map((p) => h('li', null, p)));
  $('tpl-back').focus();
}

function fieldRow(f) {
  const id = `tpl-f-${f.name}`;
  const common = { id, 'data-field': f.name, placeholder: f.example, maxlength: String(f.max_chars), spellcheck: 'false', dir: 'auto' };
  return [
    h('label', { for: id, class: f.required ? 'tpl-required' : '' }, f.label),
    f.multiline ? h('textarea', { ...common, rows: '3' }) : h('input', { ...common, type: 'text' }),
  ];
}

/** Asks for the template's fields. */
function askFields(r) {
  showView('fields', r.name, r.description || 'Fill in the fields. Any you leave empty show their name in square brackets, to fill in later.');
  fill($('tpl-fields'), r.fields.length ? r.fields.map(fieldRow) : h('div', { class: 'muted' }, 'This template has no fields to fill in.'));
  $('tpl-error').textContent = r.warnings.length ? `Worth a look: ${r.warnings.join('; ')}` : '';
  ($('tpl-fields').querySelector('[data-field]') || $('tpl-make')).focus();
}

async function make() {
  const values = {};
  for (const input of $('tpl-fields').querySelectorAll('[data-field]')) {
    const v = input.value.trim();
    if (v) values[input.dataset.field] = v;
  }
  $('tpl-make').disabled = true;
  const r = await callInOrder('template_create', picker.group === null ? { values, discard_unsaved: picker.discard } : { values, add_to: picker.group });
  $('tpl-make').disabled = false;
  if (r.kind === 'template_problems') $('tpl-error').textContent = r.problems.join(' ');
  else if (r.kind === 'error') $('tpl-error').textContent = r.message;
  else {
    close();
    picker.made(r);
  }
}

export function initTemplates() {
  $('tpl-browse').addEventListener('click', () => pick());
  $('tpl-back').addEventListener('click', showList);
  $('tpl-make').addEventListener('click', make);
  $('tpl-cancel').addEventListener('click', close);
}
