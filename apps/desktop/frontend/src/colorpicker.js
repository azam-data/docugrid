// One colour picker for the whole app: theme colours with their tints and
// shades, standard colours, recent colours, "None", and any other colour by
// the system colour chooser or a #RRGGBB code. Recent colours are kept in
// memory only (no browser storage); colours already used in the report are
// offered with them.
import { h } from './dom.js';
import { themeGrid, STANDARD, normalHex, withRecent, MAX_RECENT } from './colors.js';

let recent = [];

/** Notes a colour as just used. */
export function rememberColor(hex) {
  recent = withRecent(recent, hex);
}

export function recentColors() {
  return [...recent];
}

function swatch(hex, name, current, pick) {
  const b = h('button', {
    class: `swatch${current && current === hex ? ' active' : ''}`,
    type: 'button',
    title: `${name} (${hex})`,
    'aria-label': `${name} ${hex}`,
    dataset: { color: hex },
    onclick: () => pick(hex),
  });
  b.style.backgroundColor = hex;
  return b;
}

/**
 * The picker's body. `pick(hex or null)` runs on a choice.
 * Options: current (hex), used (colours already in the file),
 * noneLabel ("No fill", "Automatic"…; leave out for no None button).
 */
export function colorPanel({ current = '', used = [], noneLabel = '', pick }) {
  const cur = normalHex(current);
  const choose = (hex) => {
    if (hex) rememberColor(hex);
    pick(hex);
  };
  const grid = themeGrid();
  const recents = [...recent];
  for (const c of used) {
    const n = normalHex(c);
    if (n && !recents.includes(n) && recents.length < MAX_RECENT) recents.push(n);
  }
  const code = h('input', {
    class: 'cp-code',
    type: 'text',
    maxlength: 7,
    spellcheck: 'false',
    placeholder: '#RRGGBB',
    'aria-label': 'Colour code, #RRGGBB',
  });
  code.value = cur || '';
  const chooser = h('input', { class: 'cp-chooser', type: 'color', 'aria-label': 'Choose any colour' });
  chooser.value = (cur || '#FEF3C7').toLowerCase();
  chooser.addEventListener('input', () => {
    code.value = chooser.value.toUpperCase();
  });
  const useCode = () => {
    const hex = normalHex(code.value);
    if (!hex) {
      code.classList.add('invalid');
      code.focus();
      return;
    }
    choose(hex);
  };
  code.addEventListener('input', () => {
    code.classList.remove('invalid');
    const hex = normalHex(code.value);
    if (hex) chooser.value = hex.toLowerCase();
  });
  code.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      useCode();
    }
  });
  return h(
    'div',
    { class: 'cp-panel' },
    noneLabel ? h('button', { class: 'btn-subtle cp-none', type: 'button', onclick: () => pick(null) }, `✕ ${noneLabel}`) : null,
    h('div', { class: 'panel-label' }, 'Theme colours'),
    h(
      'div',
      { class: 'cp-theme', role: 'group', 'aria-label': 'Theme colours' },
      grid.map((row, r) => h('div', { class: `cp-row${r === 0 ? ' cp-row-base' : ''}` }, row.map((c) => swatch(c.hex, c.name, cur, choose)))),
    ),
    h('div', { class: 'panel-label' }, 'Standard colours'),
    h('div', { class: 'cp-row', role: 'group', 'aria-label': 'Standard colours' }, STANDARD.map(([hex, name]) => swatch(hex, name, cur, choose))),
    recents.length
      ? [
          h('div', { class: 'panel-label' }, 'Recent colours'),
          h('div', { class: 'cp-row cp-recent', role: 'group', 'aria-label': 'Recent colours' }, recents.map((hex) => swatch(hex, 'Recent', cur, choose))),
        ]
      : null,
    h('div', { class: 'panel-label' }, 'More colours'),
    h('div', { class: 'cp-more' }, chooser, code, h('button', { class: 'btn-primary', type: 'button', onclick: useCode }, 'Use')),
  );
}
