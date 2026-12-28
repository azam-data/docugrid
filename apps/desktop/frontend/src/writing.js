// The user's writing settings (Phase 11 part 5): spelling, their own words,
// AutoCorrect, (Phase WP) the ruler, the symbols used last, autosave and
// versions kept by saving, and (Phase 13) the editor picked under View.
// The app core keeps them; each part of the screen that uses them listens
// for the store event 'writing-settings'.
import { toast } from './dom.js';
import { emit } from './store.js';
import { call } from './ipc.js';

/** Sends `cmd` (`writing_settings`, `set_writing_settings`, `learn_word`)
 * and passes the settings on. False, with a note, when it was refused. */
export async function askWriting(cmd, args) {
  const r = await call(cmd, args);
  if (r.kind !== 'writing_settings') {
    toast(r.message || 'The writing settings could not be changed.', 'error');
    return false;
  }
  emit('writing-settings', r);
  return true;
}
