// The user's name on their comments and tracked changes (Phase TC). It is
// one of the writing settings.
import { toast } from './dom.js';
import { dialog } from './calc.js';
import { on } from './store.js';
import { askWriting } from './writing.js';

let current = '';

/** Listens for the settings; before anything uses the name. */
export function initUserName() {
  on('writing-settings', ({ name }) => {
    current = name;
  });
}

/** '' until they have said. */
export const userName = () => current;

/** False, with a note, when it can't be that. */
export async function setName(value) {
  const name = value.trim();
  if (!name) {
    toast('Type your name first.', 'error');
    return false;
  }
  return askWriting('set_writing_settings', { name });
}

/** The window to type the name in; `then` runs once it is kept. */
export function askName(then = () => {}) {
  const fields = [{ id: 'name', label: 'Name', value: current }];
  dialog('Your name', 'Shown on the comments and tracked changes you make from now on, in all your reports.', fields, 'Save', async ({ name }) => {
    const ok = await setName(name);
    if (ok) then();
    return ok;
  });
}
