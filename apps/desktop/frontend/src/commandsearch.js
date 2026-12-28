// The search box at the end of the ribbon's tabs (Phase 13): type a few
// letters of a command's name and press Enter to use it, wherever its
// button is. Alt+Q goes to the box, as in Word.
import { $, placeNear, show } from './dom.js';
import { store } from './store.js';
import { focusDocument } from './pageedit.js';
import { ribbonCommands, useCommand, whyNot } from './ribbon.js';
import { findCommands, shortcutIn } from './commandmodel.js';
import { picker } from './picker.js';

const PANEL_NAMES = { document: 'Document', calc: 'Tables & Calc', charts: 'Charts', data: 'Data Panel', publish: 'Publish' };

/** Back to the report, or to the cells. */
function back() {
  if (store.workspace === 'document') focusDocument();
  else if (store.workspace === 'calc') $('calc-grid-container').focus({ preventScroll: true });
  else $('command-text').blur();
}

/** `shell()` gives the commands that aren't on the ribbon: `{ label, tip,
 * where, also, run, el }`, `el` being their button if they have one. */
export function initCommandSearch(shell) {
  const input = $('command-text');
  const list = $('command-list');

  const commands = () => [
    ...ribbonCommands().map((c) => ({ ...c, why: whyNot(c) })),
    ...shell().map((c) => ({ ...c, why: c.el?.disabled ? 'Not possible right now' : null })),
  ];

  const row = (command) => {
    const { label, tip, why, panel, where } = command;
    const there = panel && panel !== store.workspace;
    return { label, tip, why, command, keys: shortcutIn(tip), detail: there ? `Go to ${PANEL_NAMES[panel]} › ${where}` : where };
  };

  const close = () => {
    box.clear();
    show(list, false);
  };

  const box = picker(input, list, {
    rows(text) {
      const found = findCommands(commands(), text, store.workspace).map(row);
      show(list, text !== '');
      return found.length || !text ? found : 'No command has a name like that. Try another word, or press F1 for Help.';
    },
    take({ command }) {
      close();
      if (command.panel) useCommand(command);
      else {
        back();
        command.run();
      }
    },
    leave() {
      close();
      back();
    },
  });

  input.addEventListener('blur', close);
  // After the picker's own listener: placing it needs its new height.
  input.addEventListener('input', () => input.value.trim() && placeNear(list, input.getBoundingClientRect()));
}

/** Puts the keyboard in the box (Alt+Q), unless a window is open. */
export function openCommandSearch() {
  if (!document.querySelector('.modal-backdrop:not(.hidden)')) $('command-text').focus();
}
