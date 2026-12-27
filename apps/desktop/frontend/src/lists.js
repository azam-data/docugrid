// Home > Paragraph > List formats (Phase 12): which numbers or bullets a
// level of the list has, where its numbers start, and moving an item a level
// in or out; on the list at the caret on the pages or in the classic editor.
import { dialog } from './calc.js';
import { $, popMenu, toast } from './dom.js';
import { editorCommands, editorView, formatSelection } from './editor.js';
import { BULLETS, cleanLook, isMarker, markerAt, MAX_LEVELS, MAX_START, NUMBERS, withMarker } from './listlook.js';
import { listHere, moveItem } from './listmodel.js';
import { focusDocument, pagesText } from './pageedit.js';

function onList(command) {
  if (pagesText.inCell()) toast('Put the cursor in a list or a paragraph first.');
  else formatSelection(command);
}

const mark = (marker) => onList(() => editorCommands.changeList((list, level) => withMarker(list, level, marker)));

/** Makes the list numbered, if it isn't, with its first number as `from`
 * says: `{ start }` or `{ continues }`. */
const numberFrom = (from) => ({ ordered, look }) => ({ ordered: true, look: cleanLook({ markers: ordered ? look?.markers : [], ...from }, true) });

function otherMarker(marker) {
  dialog(
    'Other number or bullet',
    'Type how the first item should look: 1, a, A, i or I with a full stop or brackets, such as (a) or I., or any one sign as a bullet, such as ★.',
    [{ id: 'marker', label: 'First item', value: marker }],
    'Apply',
    ({ marker: typed }) => {
      if (!isMarker(typed)) {
        toast('Use one sign, or 1, a, A, i or I with a full stop or brackets, such as (a).', 'error');
        return false;
      }
      mark(typed);
      return true;
    },
  );
}

function startAt(look) {
  dialog(
    'First number',
    'The number of the list’s first item. For letters, 3 is c.',
    [{ id: 'start', label: `Start at (1 to ${MAX_START})`, type: 'number', min: 1, max: MAX_START, value: String(look?.start ?? 1) }],
    'Apply',
    ({ start }) => {
      if (!Number.isInteger(start) || start < 1 || start > MAX_START) {
        toast(`A list starts at a whole number from 1 to ${MAX_START}.`, 'error');
        return false;
      }
      onList(() => editorCommands.changeList(numberFrom({ start })));
      return true;
    },
  );
}

async function listMenu(e) {
  const box = e.currentTarget.getBoundingClientRect();
  const here = await pagesText.read(() => listHere(editorView().state));
  const { ordered, look } = here?.node.attrs ?? { ordered: false, look: null };
  const level = here ? here.path.length - 1 : 0;
  const now = here && markerAt(look, ordered, level);
  const ticked = (on, words) => (on ? `✓ ${words}` : words);
  const kinds = (list) => list.map(([marker, words]) => [ticked(marker === now, words), () => mark(marker)]);
  const move = (inwards) => (here && moveItem(here.node, here.path, inwards) ? () => onList(() => editorCommands.moveItem(inwards)) : null);
  const numbered = Boolean(here) && ordered;
  popMenu(
    [
      here ? `Items at level ${level + 1} of ${MAX_LEVELS}` : 'Make this paragraph a list',
      ...kinds(NUMBERS),
      ...kinds(BULLETS),
      ['Other…', () => otherMarker(now || '(a)')],
      null,
      [ticked(look?.continues, 'Continue the list above'), numbered ? () => onList(() => editorCommands.changeList(numberFrom({ continues: !look?.continues }))) : null, 'Its numbers go on from the last list above with the same kind of numbers'],
      [look?.start ? `✓ Start at ${look.start}…` : 'Start at…', numbered ? () => startAt(look) : null],
      null,
      ['Move the item in', move(true), 'Under the item above it (Tab at the start of the item)'],
      ['Move the item out', move(false), 'Up a level (Shift+Tab at the start of the item)'],
    ],
    box.left,
    box.bottom + 4,
    'List formats',
    focusDocument,
  );
}

export function initLists() {
  $('fmt-list').addEventListener('mousedown', (e) => e.preventDefault());
  $('fmt-list').addEventListener('click', listMenu);
}
