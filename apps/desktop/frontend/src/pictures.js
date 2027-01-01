// Pictures on their way into the report (Phase 17): picking one, and Layout >
// Pictures in the file. The core shrinks them and says what it did.
import { dialog } from './calc.js';
import { h, toast } from './dom.js';
import { call } from './ipc.js';
import { focusDocument } from './pageedit.js';
import { formFields } from './pageform.js';
import { store } from './store.js';
import { changeTheme } from './themechange.js';

/** Has the person pick a picture and brings it into the file: the core's
 * answer, or null when there is none. `asShapes` redraws a logo as shapes. */
export async function pickPicture(asShapes = false) {
  const r = await call('insert_image', { as_shapes: asShapes });
  if (r.kind === 'error') toast(r.message, 'error');
  if (r.kind !== 'image') return null;
  if (r.note) toast(r.note);
  return r;
}

/** Opens the Pictures in the file window. */
export function openPicturesInFile() {
  const full = Boolean(store.state?.keep_full_pictures);
  const { tick, read } = formFields('pf', { full });
  const form = h(
    'div',
    { class: 'page-setup' },
    h('p', null, 'A picture that you add is made smaller when it has more in it than the page can show. It still prints sharply, and the report\u2019s file stays small.'),
    tick('full', 'Keep full pictures in this report'),
    h('p', { class: 'muted' }, 'For a picture that you will crop closely, or spread over a whole page. The file is much larger. It counts for pictures that you add from now on, and those already in the report stay as they are.'),
  );
  dialog('Pictures in the file', form, [], 'Apply', async () => {
    const on = read().full;
    if (on !== full) {
      if (!(await changeTheme('set_full_pictures', { on }, 'This could not be changed.'))) return false;
      toast(on ? 'Pictures that you add now are kept in full.' : 'Pictures that you add now are made smaller where they can be.');
    }
    window.setTimeout(focusDocument, 0);
    return true;
  });
}
