// Changes to the report's theme (page setup, its own styles, its look): how
// a window or a button sends one.
import { toast } from './dom.js';
import { callInOrder } from './ipc.js';
import { emit, setState } from './store.js';

/** Sends the request `cmd`, which answers with the report; `sorry` is what
 * to say when it gives no reason for a refusal. True when it was done. */
export async function changeTheme(cmd, args, sorry) {
  const r = await callInOrder(cmd, args);
  if (r.kind !== 'document') {
    toast(r.message || sorry, 'error');
    return false;
  }
  setState(r.state);
  emit('theme-changed');
  return true;
}
