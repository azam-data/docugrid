// A box to type in with a list under it that narrows down (Phase 13): the
// search for commands and Go to. Up and Down go through the list, Enter or
// a click takes a line, Escape leaves. The keyboard stays in the box.
import { fill, h, toast } from './dom.js';

/**
 * `rows(text)` gives the lines for what is typed: `{ label, detail, keys,
 * why }`, `why` saying why a line can't be taken now, or one string to say
 * instead of a list. `take(row)` gets the line chosen, `leave()` runs on
 * Escape. Answers with `{ draw, clear }`: `draw` lists again, `clear`
 * empties the box and the list.
 */
export function picker(input, list, { rows, take, leave }) {
  let shown = [];
  let at = -1;

  const mark = (i) => {
    at = i;
    [...list.children].forEach((el, n) => {
      el.classList.toggle('now', n === i);
      if (shown.length) el.setAttribute('aria-selected', String(n === i));
    });
    if (shown[i]) {
      input.setAttribute('aria-activedescendant', list.children[i].id);
      list.children[i].scrollIntoView({ block: 'nearest' });
    } else input.removeAttribute('aria-activedescendant');
  };

  const choose = (row) => {
    if (row?.why) toast(`${row.label}: ${row.why}.`);
    else if (row) take(row);
  };

  const line = (row, i) =>
    h(
      'div',
      { id: `${list.id}-${i}`, class: row.why ? 'pick-row off' : 'pick-row', role: 'option', 'aria-disabled': row.why ? 'true' : null, title: row.tip || null, onclick: () => choose(row) },
      h('span', { class: 'pick-label', dir: 'auto' }, row.label),
      row.keys ? h('kbd', { class: 'pick-keys' }, row.keys) : null,
      h('span', { class: 'pick-detail' }, row.why || row.detail || ''),
    );

  const draw = () => {
    const found = rows(input.value.trim());
    const note = typeof found === 'string';
    shown = note ? [] : found;
    fill(list, note ? h('p', { class: 'menu-note', role: 'status' }, found) : shown.map(line));
    input.setAttribute('aria-expanded', String(shown.length > 0));
    mark(shown.length ? 0 : -1);
  };

  const clear = () => {
    input.value = '';
    shown = [];
    fill(list);
    input.setAttribute('aria-expanded', 'false');
    mark(-1);
  };

  input.setAttribute('role', 'combobox');
  input.setAttribute('aria-autocomplete', 'list');
  input.setAttribute('aria-controls', list.id);
  input.setAttribute('aria-expanded', 'false');
  input.addEventListener('input', draw);
  input.addEventListener('keydown', (e) => {
    if (e.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step && shown.length) mark((at + step + shown.length) % shown.length);
    else if (e.key === 'Enter') choose(shown[at]);
    else if (e.key === 'Escape') leave();
    else return;
    e.preventDefault();
    e.stopPropagation();
  });
  // A press on the list leaves the keyboard in the box.
  list.addEventListener('mousedown', (e) => e.preventDefault());
  return { draw, clear };
}
