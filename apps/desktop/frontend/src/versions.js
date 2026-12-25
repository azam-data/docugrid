// Version history (Phase WP): the window with the versions kept in the
// report's file, and the one that shows what changed since. The app core
// keeps them and finds what changed.
import { $, h, fill, show, toast } from './dom.js';
import { absorb, emit, on, store } from './store.js';
import { call, callInOrder, settled } from './ipc.js';
import { askWriting } from './writing.js';
import { dialog } from './calc.js';
import { versionTitle, versionDetail, changeTitle, compareSummary } from './versionsmodel.js';

let bySaving = false;

const close = () => show($('modal-calc'), false);

const button = (label, cls, onclick) => h('button', { class: `${cls} btn-xs`, type: 'button', onclick }, label);

/** A button that acts on its second press: what it does can't be undone. */
function sureButton(label, sure, act) {
  return button(label, 'btn-subtle', (e) => {
    const b = e.currentTarget;
    if (b.dataset.sure) {
      act();
      return;
    }
    b.dataset.sure = '1';
    b.textContent = sure;
  });
}

async function goBack(version) {
  await settled();
  const r = await callInOrder('restore_version', { id: version.id });
  if (r.kind === 'error') {
    toast(r.message, 'error');
    return;
  }
  close();
  emit('open-answer', r);
  toast(`This is “${versionTitle(version, Date.now())}”. Save to keep it. The report as it was is in the version history.`);
}

const piece = (p) => h({ removed: 'del', added: 'ins' }[p.fate] || 'span', null, p.text);

function changeRow(change) {
  const { title, under } = changeTitle(change);
  return h(
    'div',
    { class: 'version-change' },
    h('div', { class: 'muted' }, h('strong', null, title), under ? h('span', { dir: 'auto' }, ` ${under}`) : null),
    change.text.length ? h('div', { class: 'version-text', dir: 'auto' }, change.text.map(piece)) : null,
  );
}

function cellTable(r) {
  if (!r.cells.length) return null;
  const more = r.more_cells ? h('p', { class: 'muted' }, `And ${r.more_cells} more cells.`) : null;
  return [
    h(
      'table',
      { class: 'version-cells' },
      h('tr', null, h('th', null, 'Tables & Calc'), h('th', null, 'Before'), h('th', null, 'After')),
      r.cells.map((c) => h('tr', null, h('td', null, c.cell), h('td', { dir: 'auto' }, piece({ fate: 'removed', text: c.before })), h('td', { dir: 'auto' }, piece({ fate: 'added', text: c.after })))),
    ),
    more,
  ];
}

/** What changed from the version `from` to another, or to the report now. */
async function openCompare(from, versions) {
  await settled();
  const now = Date.now();
  const results = h('div', { class: 'version-compare' });
  const draw = async (to) => {
    const r = await callInOrder('compare_versions', to ? { from: from.id, to } : { from: from.id });
    if (r.kind === 'error') {
      fill(results, h('p', null, r.message));
      return;
    }
    fill(results, h('p', null, compareSummary(r)), r.changes.map(changeRow), cellTable(r));
  };
  const later = versions.filter((v) => v.at > from.at);
  const pick = h(
    'select',
    { id: 'version-to', onchange: (e) => draw(e.target.value) },
    h('option', { value: '' }, 'the report as it is now'),
    later.map((v) => h('option', { value: v.id }, versionTitle(v, now))),
  );
  const intro = h('div', null, h('label', { class: 'version-to' }, 'Compared with ', pick), results);
  await draw('');
  dialog(`Changes since ${versionTitle(from, now)}`, intro, [], 'Back', () => {
    window.setTimeout(openVersions);
    return true;
  });
}

function versionRow(version, versions, redraw) {
  const now = Date.now();
  return h(
    'div',
    { class: 'recovery-row' },
    h('div', { class: 'recovery-name' }, h('strong', { dir: 'auto' }, versionTitle(version, now)), h('div', { class: 'muted' }, versionDetail(version, now))),
    button('Compare', 'btn-primary', () => openCompare(version, versions)),
    button('Go back to it', 'btn-subtle', () => goBack(version)),
    sureButton('Delete', 'Delete for good?', () => redraw('drop_versions', { id: version.id })),
  );
}

export async function openVersions() {
  if (!store.state) return;
  await settled();
  const body = h('div', { class: 'recovery-list' });
  const name = h('input', { id: 'version-name', type: 'text', maxlength: '100', placeholder: 'Name, such as “Sent to the board”', 'aria-label': 'Name of the version' });
  const all = h('div');
  const redraw = async (cmd, args = {}) => {
    const r = await callInOrder(cmd, args);
    if (r.kind === 'error') {
      toast(r.message, 'error');
      return false;
    }
    absorb(r);
    fill(body, r.versions.length ? r.versions.map((v) => versionRow(v, r.versions, redraw)) : h('p', { class: 'muted' }, 'No versions yet.'));
    fill(all, r.versions.length > 1 ? sureButton('Delete all versions', 'Delete all for good?', () => redraw('drop_versions')) : null);
    return true;
  };
  const keep = async () => {
    if (!(await redraw('keep_version', { name: name.value }))) return;
    name.value = '';
    toast('Version kept. It is in the file once you save the report.');
  };
  name.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    e.stopPropagation(); // the window's own Enter closes it
    keep();
  });
  const saving = h('input', {
    id: 'version-saving',
    type: 'checkbox',
    checked: bySaving,
    onchange: async (e) => {
      await askWriting('set_writing_settings', { keep_versions: e.target.checked });
      e.target.checked = bySaving;
    },
  });
  const intro = h(
    'div',
    null,
    h('p', null, 'Versions are kept in the report’s own file. Anyone you give the .dgd file to can open them, so delete them first if they shouldn’t. PDF and Word copies never have them.'),
    h('div', { class: 'version-keep' }, name, h('button', { class: 'btn-primary', type: 'button', onclick: keep }, 'Keep this version')),
    h('label', { class: 'check-row' }, saving, ' Also keep one when I save, up to one an hour'),
    body,
    all,
  );
  if (await redraw('versions')) dialog('Version history', intro, [], 'Close', () => true);
}

export function initVersions() {
  on('writing-settings', (s) => {
    bySaving = s.keep_versions;
  });
}
