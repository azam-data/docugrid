// Asks what a change to the look is for (Phase MD): the whole file, whose
// documents share one look, or the open document alone. A file with one
// document isn't asked.
import { h, popMenu } from './dom.js';
import { lookOf, scopeName, scopeNote, sharesLook } from './lookscopemodel.js';
import { store } from './store.js';
import { changeTheme } from './themechange.js';

export { firstScope, ownStyle, ownType } from './lookscopemodel.js';

const SCOPES = ['file', 'document'];

/** The choice at the top of a window, or null where there is none. `own`
 * says in words what the document changes of what the window shows, `pick`
 * is called with the other scope and may answer false to stay, and
 * `follow` runs once the document follows the file again (of the style
 * `style`, or of the report's look). */
export function scopeChoice({ scope, own, pick, style, follow }) {
  if (!sharesLook(store.state)) return null;
  const note = h('p', { class: 'muted', role: 'status' }, scopeNote(scope, own));
  const radio = (value) => {
    const input = h('input', { type: 'radio', name: 'look-scope', id: `look-scope-${value}`, value, checked: value === scope });
    input.addEventListener('change', () => {
      if (pick(value) === false) {
        node.querySelector(`#look-scope-${scope}`).checked = true;
        return;
      }
      scope = value;
      note.textContent = scopeNote(scope, own);
    });
    return h('label', { class: 'check-row' }, input, ' ', scopeName(store.state, value));
  };
  const back = async () => {
    if (await changeTheme('follow_file_look', style ? { style } : {}, 'The look could not be changed.')) follow();
  };
  const node = h(
    'fieldset',
    { class: 'look-scope' },
    h('legend', null, 'Change it for'),
    SCOPES.map(radio),
    note,
    own.length > 0 && h('button', { class: 'btn-subtle', type: 'button', title: 'Takes this document’s own changes away. Undo brings them back.', onclick: back }, 'Back to the file’s look'),
  );
  return node;
}

/** Asks by a menu under `el`, for a button that changes the look at once.
 * Gives 'file', 'document' or null (nothing chosen). */
export function askScope(el) {
  if (!sharesLook(store.state)) return Promise.resolve('file');
  const { left, bottom } = el.getBoundingClientRect();
  return new Promise((resolve) => {
    const items = SCOPES.map((scope) => [scopeName(store.state, scope), () => resolve(scope)]);
    // The menu closes before what was chosen runs.
    popMenu(['Change it for', ...items], left, bottom, 'What the change is for', () => queueMicrotask(() => resolve(null)));
  });
}

/** The report's look and styles as `scope` has them now. */
export const lookIn = (scope) => lookOf(store.state, scope);
