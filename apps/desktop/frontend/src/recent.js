// Recent reports (Phase 11 part 4): the list on the empty page the app
// starts with, and the Recent menu beside Open. The app core keeps the
// list and where each file is; here a report is a name and an id.
import { $, h, fill, popMenu, show, toast } from './dom.js';
import { call } from './ipc.js';
import { emit, store } from './store.js';
import { whenLabel } from './recentmodel.js';

async function recentFiles(request = 'recent_files', args = {}) {
  const r = await call(request, args);
  if (r.kind === 'error') toast(r.message, 'error');
  return r.kind === 'recent' ? r.files : [];
}

/** main.js opens it, after asking about unsaved changes. */
function open(file) {
  emit('open-recent', file.id);
}

/** The Recent menu under `button`. */
async function recentMenu(button) {
  const files = await recentFiles();
  const now = Date.now();
  const items = files.map((f) => [f.file_name, () => open(f), `Last opened or saved: ${whenLabel(f.at, now)}`]);
  const box = button.getBoundingClientRect();
  popMenu(
    items.length ? [...items, null, ['Clear this list', () => recentFiles('forget_recent')]] : [['No recent reports yet', null]],
    box.left,
    box.bottom + 4,
    'Recent reports',
  );
}

function draw(host, files) {
  const now = Date.now();
  show(host, files.length > 0);
  fill(
    host,
    h('h2', { class: 'start-title' }, 'Recent reports'),
    files.map((f) =>
      h(
        'div',
        { class: 'start-row' },
        h(
          'button',
          { class: 'start-file', type: 'button', onclick: () => open(f) },
          h('span', { class: 'start-name', dir: 'auto' }, f.file_name),
          h('span', { class: 'start-when' }, whenLabel(f.at, now)),
        ),
        h(
          'button',
          {
            class: 'start-forget',
            type: 'button',
            title: 'Take off this list (the file stays)',
            'aria-label': `Take ${f.file_name} off this list`,
            onclick: async () => draw(host, await recentFiles('forget_recent', { id: f.id })),
          },
          '✕',
        ),
      ),
    ),
  );
}

/** The recent reports for the empty page of a report not saved yet, or
 * null. The list fills in when the app core has answered. */
export function startList() {
  if (store.state && store.state.file_name) return null;
  const host = h('section', { class: 'start-recent hidden', 'aria-label': 'Recent reports' });
  // The page below takes clicks and keys as typing; these are the list's.
  for (const type of ['mousedown', 'dblclick', 'contextmenu', 'paste']) host.addEventListener(type, (e) => e.stopPropagation());
  host.addEventListener('keydown', (e) => {
    if (!e.ctrlKey && !e.metaKey) e.stopPropagation();
  });
  recentFiles().then((files) => draw(host, files));
  return host;
}

export function initRecent() {
  $('btn-recent').addEventListener('click', (e) => recentMenu(e.currentTarget));
}
