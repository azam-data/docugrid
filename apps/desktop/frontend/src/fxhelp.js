// The formula helper: while a formula is typed in a cell or the formula
// bar, a small tip under it shows the syntax of the function the caret is
// in, with the current argument in bold, as Excel does. While a function
// name is being typed, the tip lists the functions that start with it:
// Tab or a click puts the name and its "(" in, ↑ ↓ pick another.
import { h, placeNear, show } from './dom.js';
import { FUNCTIONS, argumentSlot, formulaContext, matchingNames } from './functions.js';

const tip = { el: null, input: null, names: [], pick: 0 };

function tipElement() {
  if (!tip.el) {
    tip.el = h('div', { id: 'fx-tip', class: 'fx-tip hidden', role: 'tooltip' });
    document.body.appendChild(tip.el);
  }
  return tip.el;
}

export function hideFormulaHelp() {
  if (tip.el) show(tip.el, false);
  tip.input = null;
  tip.names = [];
}

function syntaxLine(fn, index) {
  const slot = argumentSlot(fn, index);
  const parts = [h('span', { class: 'fx-name' }, fn.name), '('];
  fn.args.forEach((arg, i) => {
    if (i) parts.push(', ');
    parts.push(i === slot ? h('b', { class: 'fx-arg-now' }, arg) : h('span', null, arg));
  });
  parts.push(')');
  return h('div', { class: 'fx-syntax', 'aria-label': `${fn.name} syntax` }, parts);
}

function nameList() {
  return h(
    'div',
    { class: 'fx-names', role: 'listbox', 'aria-label': 'Functions' },
    tip.names.map((name, i) =>
      h(
        'button',
        {
          type: 'button',
          class: i === tip.pick ? 'fx-pick picked' : 'fx-pick',
          role: 'option',
          'aria-selected': i === tip.pick ? 'true' : 'false',
          title: `${name}(${FUNCTIONS.get(name).args.join(', ')})`,
          onmousedown: (e) => e.preventDefault(),
          onclick: () => acceptName(name),
        },
        h('span', { class: 'fx-name' }, name),
        h('span', { class: 'fx-group' }, FUNCTIONS.get(name).group),
      ),
    ),
  );
}

/** Redraws the tip for the input's text and caret. */
export function updateFormulaHelp(input) {
  const el = tipElement();
  const text = input.value;
  const caret = input.selectionStart ?? text.length;
  if (input.selectionEnd !== caret) {
    hideFormulaHelp();
    return;
  }
  const { call, typing } = formulaContext(text, caret);
  const before = tip.names;
  tip.names = matchingNames(typing).filter((n) => n !== typing || !text.slice(caret).startsWith('('));
  if (tip.names.join() !== before.join()) tip.pick = 0;
  if (!call && !tip.names.length) {
    hideFormulaHelp();
    return;
  }
  tip.input = input;
  el.replaceChildren(...[call ? syntaxLine(FUNCTIONS.get(call.name), call.index) : null, tip.names.length ? nameList() : null].filter(Boolean));
  placeNear(el, input.getBoundingClientRect());
}

/** Puts the picked function name (and its bracket) in place of what is typed. */
function acceptName(name) {
  const input = tip.input;
  if (!input) return;
  const caret = input.selectionStart ?? input.value.length;
  const { typing } = formulaContext(input.value, caret);
  const start = caret - typing.length;
  const after = input.value.slice(caret);
  const insert = after.startsWith('(') ? name : `${name}(`;
  input.value = input.value.slice(0, start) + insert + after;
  const at = start + insert.length + (after.startsWith('(') ? 1 : 0);
  input.setSelectionRange(at, at);
  input.focus();
  input.dispatchEvent(new Event('input', { bubbles: true }));
}

/**
 * Wires the helper to a formula input. Add it before the input's own key
 * handler: while the list shows, Tab, ↑, ↓ and Escape belong to it.
 */
export function attachFormulaHelp(input) {
  const refresh = () => updateFormulaHelp(input);
  input.addEventListener('input', refresh);
  input.addEventListener('click', refresh);
  input.addEventListener('keyup', (e) => {
    if (['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) refresh();
  });
  input.addEventListener('focus', refresh);
  input.addEventListener('blur', () => {
    if (tip.input === input) hideFormulaHelp();
  });
  input.addEventListener('keydown', (e) => {
    if (tip.input !== input || !tip.names.length || e.isComposing) return;
    let handled = true;
    if (e.key === 'Tab' && !e.shiftKey) acceptName(tip.names[tip.pick]);
    else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const n = tip.names.length;
      tip.pick = (tip.pick + (e.key === 'ArrowDown' ? 1 : n - 1)) % n;
      refresh();
    } else if (e.key === 'Escape') {
      tip.names = [];
      show(tipElement(), false);
    } else handled = false;
    if (handled) {
      e.preventDefault();
      e.stopImmediatePropagation();
    }
  });
}
