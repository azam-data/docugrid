// Keeping work safe (Phase WP): every few minutes unsaved changes go into a
// recovery copy, or into the report's file when autosave is on. The app core
// decides which and does it; here is when, and the window that offers copies
// back after a crash.
import { $, h, fill, show, toast } from './dom.js';
import { emit, on, absorb, store } from './store.js';
import { call, callInOrder, settled } from './ipc.js';
import { askWriting } from './writing.js';
import { dialog } from './calc.js';
import { whenLabel } from './recentmodel.js';

/** From the first unsaved change to the copy. */
const EVERY_MS = 2 * 60 * 1000;
/** Writing a long report takes a moment, so it waits for a rest in the
 * typing, but not for ever. */
const REST_MS = 3000;
const LONGEST_WAIT_MS = 60 * 1000;

let timer = null;
let lastInput = 0;
let autosave = false;
let told = ''; // the last problem shown

function plan(state) {
  if (state.dirty && timer === null) timer = window.setTimeout(keepSafe, EVERY_MS, Date.now() + EVERY_MS);
}

async function keepSafe(due) {
  const now = Date.now();
  if (now - lastInput < REST_MS && now - due < LONGEST_WAIT_MS) {
    timer = window.setTimeout(keepSafe, REST_MS, due);
    return;
  }
  await settled();
  const r = await callInOrder('keep_safe');
  timer = null;
  const problem = r.kind === 'error' ? r.message : r.problem || '';
  if (problem && problem !== told) toast(problem, 'error');
  told = problem;
  // Still unsaved after a copy: this plans the next one.
  if (r.kind === 'error') plan(store.state);
  else absorb(r);
}

const close = () => show($('modal-calc'), false);

function copyRow(copy, redraw) {
  const what = [whenLabel(copy.at, Date.now()), copy.protected ? 'asks for its passphrase' : ''].filter(Boolean).join(', ');
  return h(
    'div',
    { class: 'recovery-row' },
    h('div', { class: 'recovery-name' }, h('strong', { dir: 'auto' }, copy.name), h('div', { class: 'muted' }, what)),
    h(
      'button',
      {
        class: 'btn-primary btn-xs',
        type: 'button',
        onclick: () => {
          close();
          emit('open-recovered', copy.id);
        },
      },
      'Open',
    ),
    h(
      'button',
      {
        class: 'btn-subtle btn-xs',
        type: 'button',
        onclick: async (e) => {
          // A second press: a copy can't be brought back.
          const button = e.currentTarget;
          if (!button.dataset.sure) {
            button.dataset.sure = '1';
            button.textContent = 'Delete for good?';
            return;
          }
          const r = await call('drop_recovery', { id: copy.id });
          if (r.kind === 'error') toast(r.message, 'error');
          else if (r.copies.length) redraw(r.copies);
          else close();
        },
      },
      'Delete',
    ),
  );
}

/** The window with the copies left behind. Unasked (at the start) it shows
 * only when there are some. */
export async function openRecovery(asked = true) {
  const r = await call('recovery_copies');
  if (r.kind !== 'recovery_copies' || !r.copies.length) {
    if (asked) toast(r.message || 'There are no recovered reports.');
    return;
  }
  const list = h('div', { class: 'recovery-list' });
  const draw = (copies) => fill(list, copies.map((c) => copyRow(c, draw)));
  draw(r.copies);
  const intro = h('div', null, h('p', null, 'DocuGrid closed before these changes were saved. Open one to look at it, then save it. Any you leave stay here.'), list);
  dialog('Recovered reports', intro, [], 'Close', () => true);
}

/** Said once a copy is open. */
export function tellRecovered(state) {
  if (!state.recovered) return;
  toast(state.file_name ? 'This is the recovered report. Check it, then save it.' : 'This is the recovered report. Its file is new, changed or gone, so Save will ask where to keep it.');
}

export const autosaveOn = () => autosave;

export async function toggleAutosave() {
  if (!(await askWriting('set_writing_settings', { autosave: !autosave }))) return;
  toast(autosave ? 'Autosave is on: reports that have a file are saved every few minutes.' : 'Autosave is off. Recovery copies are still made.');
}

export function initSafety() {
  on('state', plan);
  on('writing-settings', (s) => {
    autosave = s.autosave;
  });
  for (const type of ['keydown', 'pointerdown']) {
    document.addEventListener(type, () => (lastInput = Date.now()), { capture: true, passive: true });
  }
}
