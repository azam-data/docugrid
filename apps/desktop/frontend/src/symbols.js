// Insert > Symbol (Phase WP): a panel of symbols that stays open while they
// are put in at the cursor, on the pages or in the classic editor. The app
// core keeps the ones used last with the user's writing settings.
import { $, fill, h, hideOnOutsideClick, placeNear, show } from './dom.js';
import { editorCommands } from './editor.js';
import { on } from './store.js';
import { askWriting } from './writing.js';
import { SYMBOLS, symbolFace, symbolName, UNSEEN, withRecent } from './symbolmodel.js';

let recent = [];

function put(symbol) {
  editorCommands.symbol(symbol);
  recent = withRecent(recent, symbol);
  askWriting('set_writing_settings', { symbols: recent });
}

function button(symbol, title = symbolName(symbol)) {
  const face = symbolFace(symbol);
  return h('button', { class: face === symbol ? 'symbol' : 'symbol wide', type: 'button', title, 'aria-label': symbolName(symbol), onclick: () => put(symbol) }, face);
}

const group = (name, buttons) => [h('div', { class: 'panel-label' }, name), h('div', { class: 'symbol-grid' }, buttons)];

function draw() {
  fill($('popover-symbols'), [
    ...(recent.length ? group('Used last', recent.map((s) => button(s))) : []),
    ...SYMBOLS.flatMap(([name, list]) => group(name, list.map(([s]) => button(s)))),
    ...group('Spaces and joiners', UNSEEN.map(([s, , does]) => button(s, does))),
  ]);
}

export function openSymbols(e) {
  const panel = $('popover-symbols');
  draw();
  placeNear(panel, e.currentTarget.getBoundingClientRect());
  hideOnOutsideClick(panel);
}

export function initSymbols() {
  const panel = $('popover-symbols');
  // The cursor stays where it is.
  panel.addEventListener('mousedown', (e) => e.preventDefault());
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') show(panel, false);
  });
  on('writing-settings', ({ symbols }) => {
    recent = symbols;
  });
}
