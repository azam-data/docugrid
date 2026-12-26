// Track changes (Phase TC): the button that turns it on, and whose changes
// they are. `trackmodel.js` has what tracking does to an edit.
import { $, toast } from './dom.js';
import { callInOrder } from './ipc.js';
import { absorb, on, store } from './store.js';
import { stamp } from './commentsmodel.js';
import { NO_NAME } from './trackmodel.js';
import { askName, userName } from './username.js';

const isOn = () => Boolean(store.state?.track_changes);

/** `{ author, at }` for a change made now, or null while changes are not
 * tracked. */
export const trackingBy = () => (isOn() ? { author: userName() || NO_NAME, at: stamp(new Date()) } : null);

async function set(value) {
  const r = await callInOrder('edit', { label: value ? 'Track changes' : 'Stop tracking changes', commands: [{ op: 'set_track_changes', on: value }] });
  if (r.kind === 'error') toast(r.message, 'error');
  else absorb(r);
}

/** Turns tracking on or off, for this report; the first time it asks for
 * the user's name. */
export function toggleTracking() {
  if (isOn()) set(false);
  else if (userName()) set(true);
  else askName(() => set(true));
}

export function initTracking() {
  $('btn-track').addEventListener('click', toggleTracking);
  on('state', () => {
    $('btn-track').classList.toggle('btn-active', isOn());
    $('btn-track').setAttribute('aria-pressed', String(isOn()));
  });
}
