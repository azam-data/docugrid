// The Documents panel (Phase MD): the documents of the file in their groups,
// left of the outline. A click opens one; its menu renames, copies, moves and
// deletes it. The documents share the file's tables, charts and look, and only
// the open one is laid out.
import { $, fill, h, popMenu, show, toast } from './dom.js';
import { absorb, emit, on, store } from './store.js';
import { callInOrder, settled } from './ipc.js';
import { dialog } from './calc.js';
import { editorView } from './editor.js';
import { openDetails } from './details.js';
import { openSettings } from './settings.js';
import { openTemplates } from './templates.js';
import { deletedNote, dropPlace, freeGroupName, placeOf, stepPlace } from './documentsmodel.js';

const NEW_GROUP = ''; // no group can be called this

const panel = {
  open: false,
  groups: [],
  /** What the last delete took away, while it can come back. */
  deleted: null,
  folded: new Set(),
  /** A drag has just ended: its click is no click. */
  dragged: false,
  /** Where the cursor was in each document when it was left. */
  cursors: new Map(),
  /** What the list was last drawn for. */
  drawn: '',
  /** The next document that loads is one of this file, opened from here. */
  switching: false,
};

// ---------------------------------------------------------------- requests

/** Sends a change of the list. The answer is the new list, or the open
 * document when that is another one now. */
async function change(cmd, args = {}) {
  await settled();
  panel.cursors.set(store.state.document, editorView().state.selection.from);
  const r = await callInOrder(cmd, args);
  if (r.kind === 'error') {
    toast(r.message, 'error');
    return false;
  }
  if (r.kind === 'document') openAnswer(r);
  else if (r.kind === 'documents') take(r);
  return true;
}

function take(r) {
  panel.groups = r.groups;
  panel.deleted = r.deleted ?? null;
  panel.drawn = drawnFor(r.state);
  absorb(r);
  draw();
}

/** Shows a document of this file that the app core has just opened. */
function openAnswer(r) {
  panel.switching = true;
  emit('open-answer', { ...r, cursor: panel.cursors.get(r.state.document) });
  panel.switching = false;
}

/** What a list drawn earlier may be out of date by: an edit can change the
 * open document's title, by which the list calls it. */
const drawnFor = (s) => (s ? [s.document, s.documents, s.document_name].join('\n') : '');

async function reload() {
  const r = await callInOrder('documents');
  if (r.kind === 'documents') take(r);
}

const openDocument = (id) => (id === store.state?.document ? null : change('switch_document', { id }));

async function remove(cmd, args, what) {
  if (await change(cmd, args)) toast(deletedNote(what));
}

// ---------------------------------------------------------------- windows

const groupField = (value) => ({
  id: 'group',
  label: 'Group',
  type: 'select',
  options: [...panel.groups.map((g) => [g.name, g.name]), [NEW_GROUP, 'New group…']],
  value,
});

/** The group picked in `groupField`; for a new one, a name to change later. */
const pickedGroup = (value) => (value === NEW_GROUP ? freeGroupName(panel.groups) : value);

const openGroup = () => panel.groups.find((g) => g.documents.some((d) => d.open))?.name ?? panel.groups[0]?.name;

function newDocument(group = openGroup()) {
  dialog(
    'New document in this file',
    'It shares the file’s tables, charts and look. Its text, settings, comments and versions are its own.',
    [{ id: 'title', label: 'Title', value: '' }, groupField(group)],
    'Add document',
    (v) => change('add_document', { title: v.title || 'Untitled document', group: pickedGroup(v.group) }),
  );
}

function rename(doc) {
  dialog(
    'Rename document',
    'The name in this list. Leave it empty to show the document’s title.',
    [{ id: 'name', label: 'Name', value: doc.name }],
    'Rename',
    (v) => change('rename_document', { id: doc.id, name: v.name || null }),
  );
}

function moveToGroup(doc) {
  const { group } = placeOf(panel.groups, doc.id);
  dialog('Move to group', `“${doc.name}” is in one group at a time. To have it in two, duplicate it.`, [groupField(panel.groups[group].name)], 'Move', (v) =>
    change('move_document', { id: doc.id, group: pickedGroup(v.group) }),
  );
}

function askGroupName(title, value, ok, done) {
  dialog(title, 'Groups keep documents of a kind together, such as Monthly report or Board memo.', [{ id: 'name', label: 'Name', value }], ok, done);
}

const newGroup = () => askGroupName('New group', freeGroupName(panel.groups), 'Add group', (v) => change('add_group', { name: v.name }));

function move(doc, step) {
  const to = stepPlace(panel.groups, doc.id, step);
  return to ? change('move_document', { id: doc.id, ...to }) : null;
}

/** Runs `then` with the document open: its settings and details are of the
 * open one. */
async function withOpen(doc, then) {
  if (!doc.open) await openDocument(doc.id);
  if (store.state.document === doc.id) then();
}

// ---------------------------------------------------------------- menus

function newMenu(button, group) {
  const box = button.getBoundingClientRect();
  popMenu(
    [
      ['Empty document…', () => newDocument(group), 'Add an empty document to this file'],
      ['From a template…', () => openTemplates(group ?? openGroup(), openAnswer), 'Add a letter, memo or report from a template to this file, with the tables and charts it brings'],
      group ? null : ['Group…', newGroup, 'Add a group to put documents in'],
    ].filter(Boolean),
    box.left,
    box.bottom + 4,
    'New document',
  );
}

function documentMenu(doc, x, y) {
  const last = panel.groups.reduce((n, g) => n + g.documents.length, 0) === 1;
  popMenu(
    [
      ['Open', doc.open ? null : () => openDocument(doc.id)],
      ['Rename…', () => rename(doc), 'F2'],
      ['Duplicate', () => change('duplicate_document', { id: doc.id }), 'A copy of its text, settings and comments, beside it. The tables and charts stay shared.'],
      ['Move to group…', () => moveToGroup(doc)],
      ['Move up', stepPlace(panel.groups, doc.id, -1) && (() => move(doc, -1)), 'Alt+Shift+Up'],
      ['Move down', stepPlace(panel.groups, doc.id, 1) && (() => move(doc, 1)), 'Alt+Shift+Down'],
      null,
      ['Document settings…', () => withOpen(doc, openSettings), 'Values such as the period, that give this document its own numbers'],
      ['Document details…', () => withOpen(doc, openDetails), 'Title, author, subject and keywords'],
      null,
      ['Delete', last ? null : () => remove('delete_document', { id: doc.id }, `“${doc.name}”`), last ? 'A file has at least one document' : 'You can bring it back until you close this report'],
    ],
    x,
    y,
    doc.name,
  );
}

function groupMenu(group, x, y) {
  const at = panel.groups.indexOf(group);
  const { name } = group;
  const others = panel.groups.some((g) => g !== group && g.documents.length);
  const moveTo = (to) => () => change('move_group', { name, at: to });
  popMenu(
    [
      ['New document here…', () => newDocument(name)],
      ['New from a template here…', () => openTemplates(name, openAnswer)],
      null,
      ['Rename…', () => askGroupName('Rename group', name, 'Rename', (v) => change('rename_group', { name, to: v.name }))],
      ['Move up', at > 0 ? moveTo(at - 1) : null],
      ['Move down', at < panel.groups.length - 1 ? moveTo(at + 1) : null],
      null,
      ['Export as one file…', group.documents.length ? () => emit('export-group', name) : null, 'All its documents in one PDF or Word file'],
      ['Print…', group.documents.length ? () => emit('print', name) : null, 'All its documents, as their one PDF has them'],
      null,
      [
        'Delete',
        others ? () => remove('delete_group', { name }, `The group “${name}”`) : null,
        others ? 'With the documents in it. You can bring them back until you close this report' : 'A file has at least one document',
      ],
    ],
    x,
    y,
    name,
  );
}

const under = (button, menu, what) => {
  const box = button.getBoundingClientRect();
  menu(what, box.left, box.bottom + 2);
};

// ---------------------------------------------------------------- the list

function moreButton(menu, what, name) {
  return h(
    'button',
    {
      class: 'ol-act doc-more',
      type: 'button',
      tabindex: '-1',
      title: 'Rename, move, delete…',
      'aria-label': `More for ${name}`,
      'aria-haspopup': 'menu',
      onclick: (e) => {
        e.stopPropagation();
        under(e.currentTarget, menu, what);
      },
    },
    '⋯',
  );
}

function documentRow(doc) {
  const row = h(
    'div',
    {
      class: `ol-row doc-row${doc.open ? ' active' : ''}`,
      role: 'treeitem',
      'aria-level': '2',
      'aria-selected': String(doc.open),
      tabindex: doc.open ? '0' : '-1',
      title: `${doc.name}\nClick to open. Drag to move. Right-click for more.`,
      'data-document': doc.id,
      onclick: () => !panel.dragged && openDocument(doc.id),
    },
    h('span', { class: 'ol-label', dir: 'auto' }, doc.name),
    moreButton(documentMenu, doc, doc.name),
  );
  row.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    documentMenu(doc, e.clientX, e.clientY);
  });
  return row;
}

function groupRow(group) {
  const folded = panel.folded.has(group.name);
  const row = h(
    'div',
    {
      class: 'ol-row doc-group',
      role: 'treeitem',
      'aria-level': '1',
      'aria-expanded': String(!folded),
      tabindex: '-1',
      title: group.name,
      'data-group': group.name,
      onclick: () => fold(group.name, !folded),
    },
    h('span', { class: 'doc-fold', 'aria-hidden': 'true' }, folded ? '▸' : '▾'),
    h('span', { class: 'ol-label', dir: 'auto' }, group.name),
    h('span', { class: 'muted tabular' }, String(group.documents.length)),
    moreButton(groupMenu, group, group.name),
  );
  row.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    groupMenu(group, e.clientX, e.clientY);
  });
  return row;
}

function fold(name, folded) {
  if (folded) panel.folded.add(name);
  else panel.folded.delete(name);
  draw();
}

function draw() {
  if (!panel.open) return;
  const list = $('document-list');
  const focused = list.contains(document.activeElement) ? keyOf(document.activeElement) : null;
  fill(
    list,
    panel.groups.flatMap((g) => [groupRow(g), ...(panel.folded.has(g.name) ? [] : g.documents.map(documentRow))]),
  );
  if (focused) focusRow(rows().find((r) => keyOf(r) === focused) ?? list.querySelector('.active'));
  show($('documents-deleted'), panel.deleted !== null);
  $('documents-deleted-name').textContent = panel.deleted === null ? '' : `“${panel.deleted}” was deleted.`;
}

const rows = () => [...$('document-list').querySelectorAll('.ol-row')];
const keyOf = (row) => row.dataset?.document ?? `group ${row.dataset?.group}`;

function focusRow(row) {
  if (!row) return;
  for (const r of rows()) r.tabIndex = r === row ? 0 : -1;
  row.focus();
}

const documentOf = (row) => panel.groups.flatMap((g) => g.documents).find((d) => d.id === row?.dataset.document);

/** Up and Down go between rows, Left and Right fold a group, Enter opens,
 * F2 renames, Delete deletes and Alt+Shift+Up and Down move. */
function onKey(e) {
  const row = e.target.closest('.ol-row');
  if (!row || e.target !== row) return;
  const doc = documentOf(row);
  const group = panel.groups.find((g) => g.name === row.dataset.group);
  const step = { ArrowUp: -1, ArrowDown: 1 }[e.key];
  if (step && e.altKey && e.shiftKey) {
    if (doc) move(doc, step);
  } else if (step) {
    focusRow(rows()[rows().indexOf(row) + step]);
  } else if (e.key === 'Enter') {
    row.click();
  } else if (group && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
    fold(group.name, e.key === 'ArrowLeft');
  } else if (doc && e.key === 'F2') {
    rename(doc);
  } else if (doc && e.key === 'Delete') {
    remove('delete_document', { id: doc.id }, `“${doc.name}”`);
  } else if (e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) {
    row.querySelector('.doc-more').click();
  } else {
    return;
  }
  e.preventDefault();
  e.stopPropagation();
}

// ---------------------------------------------------------------- dragging

// With the mouse alone: in the Windows app the web view's own drag and drop
// is taken up by files dropped on the window.

/** How far the mouse goes before a press is a drag (CSS pixels). */
const DRAG_FROM = 5;

function clearDrop() {
  for (const r of rows()) r.classList.remove('drop-above', 'drop-below', 'drop-in');
}

/** Where document `id` would go from here: { row, mark, to }. */
function dropAt(id, x, y) {
  const row = document.elementFromPoint(x, y)?.closest('#document-list .ol-row');
  if (!row) return null;
  if (row.dataset.group !== undefined) return { row, mark: 'drop-in', to: { group: row.dataset.group } };
  const box = row.getBoundingClientRect();
  const below = y > box.top + box.height / 2;
  const to = dropPlace(panel.groups, id, row.dataset.document, below);
  return to && { row, mark: below ? 'drop-below' : 'drop-above', to };
}

function startDrag(e) {
  const id = e.button === 0 && !e.target.closest('.doc-more') && e.target.closest('.doc-row')?.dataset.document;
  if (!id) return;
  let dragging = false;
  let drop = null;
  const onMove = (m) => {
    dragging ||= Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) > DRAG_FROM;
    if (!dragging) return;
    m.preventDefault();
    clearDrop();
    drop = dropAt(id, m.clientX, m.clientY);
    drop?.row.classList.add(drop.mark);
  };
  const stop = () => {
    document.removeEventListener('mousemove', onMove);
    document.removeEventListener('mouseup', onUp);
    document.removeEventListener('keydown', onEscape, true);
    clearDrop();
  };
  const onUp = () => {
    stop();
    if (!dragging) return;
    // The click that ends a drag opens nothing.
    panel.dragged = true;
    window.setTimeout(() => (panel.dragged = false), 0);
    if (drop) change('move_document', { id, ...drop.to });
  };
  const onEscape = (k) => k.key === 'Escape' && stop();
  document.addEventListener('mousemove', onMove);
  document.addEventListener('mouseup', onUp);
  document.addEventListener('keydown', onEscape, true);
}

// ---------------------------------------------------------------- start

export function showDocuments(open = true) {
  panel.open = open;
  show($('documents-panel'), open);
  $('btn-documents').classList.toggle('btn-active', open);
  $('btn-documents').setAttribute('aria-pressed', String(open));
  if (open) reload();
}

export function initDocuments() {
  on('document-loaded', () => {
    if (!panel.switching) {
      // Another file. One with several documents shows them.
      panel.cursors.clear();
      panel.folded.clear();
      panel.open ||= store.state.documents > 1;
    }
    if (panel.open) showDocuments();
  });
  on('state', (s) => {
    if (panel.open && drawnFor(s) !== panel.drawn) {
      panel.drawn = drawnFor(s);
      reload();
    }
  });
  $('btn-documents').addEventListener('click', () => showDocuments(!panel.open));
  $('documents-close').addEventListener('click', () => showDocuments(false));
  on('undo-opened', openAnswer);
  on('documents-changed', () => {
    if (panel.open) reload();
  });
  $('btn-document-new').addEventListener('click', (e) => newMenu(e.currentTarget));
  $('documents-restore').addEventListener('click', () => change('restore_deleted'));
  $('document-list').addEventListener('keydown', onKey);
  $('document-list').addEventListener('mousedown', startDrag);
}
