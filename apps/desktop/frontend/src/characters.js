// Home > Font > Characters (Phase WP): small capitals, letter spacing and a
// paragraph's large first letter, on what is selected on the pages or in the
// classic editor. Superscript and subscript are buttons of their own.
import { dialog } from './calc.js';
import { LETTER_SPACINGS, MAX_SPACING, MIN_SPACING, spacingFrom } from './charactermodel.js';
import { $, popMenu, toast } from './dom.js';
import { editorCommands, editorView, formatSelection } from './editor.js';
import { focusDocument, pagesText } from './pageedit.js';
import { shownFormat } from './ownstylesmodel.js';
import { changeFormat, spacedBlock } from './paragraph.js';
import { DROP_CAPS, withFormat } from './paragraphmodel.js';
import { lookHere } from './quickdoc.js';
import { store } from './store.js';

function onText(command) {
  if (pagesText.inCell()) toast('A table cell’s text and look are changed in Tables & Calc.');
  else formatSelection(command);
}

const setSpacing = (tenths) => onText(() => editorCommands.letterSpacing(tenths));

function otherSpacing(now) {
  dialog(
    'Letter spacing',
    `More room between the letters of the selected text, or less with a number below 0. ${MIN_SPACING / 10} to ${MAX_SPACING / 10} points. Arabic letters join, so they stay as they are.`,
    [{ id: 'spacing', label: 'Points', value: String(now / 10) }],
    'Apply',
    ({ spacing }) => {
      const tenths = spacingFrom(spacing);
      if (tenths === undefined) {
        toast(`Letter spacing must be ${MIN_SPACING / 10} to ${MAX_SPACING / 10} points.`, 'error');
        return false;
      }
      setSpacing(tenths);
      return true;
    },
  );
}

async function charactersMenu(e) {
  const box = e.currentTarget.getBoundingClientRect();
  const look = await pagesText.read(() => lookHere(editorView()));
  const block = await spacedBlock();
  const mark = (name) => look?.marks.find((m) => m.type.name === name);
  const spacing = Number(mark('letter_spacing')?.attrs.value ?? 0);
  const ticked = (on, words) => (on ? `✓ ${words}` : words);
  const drop = block?.type.name === 'paragraph' ? (shownFormat(block.attrs.format, store.state?.styles)?.drop_cap_lines ?? 0) : null;
  popMenu(
    [
      [ticked(mark('small_caps'), 'Small capitals'), () => onText(() => editorCommands.smallCaps())],
      null,
      ...LETTER_SPACINGS.map(([tenths, words]) => [ticked(tenths === spacing, words), () => setSpacing(tenths || null)]),
      ['Other letter spacing…', () => otherSpacing(spacing)],
      null,
      ...DROP_CAPS.map(([lines, words]) => [
        ticked(lines === drop, lines ? `Large first letter: ${words}` : 'No large first letter'),
        drop === null ? null : () => changeFormat((f) => withFormat(f, { drop_cap_lines: lines || undefined })),
      ]),
    ],
    box.left,
    box.bottom + 4,
    'Characters',
    focusDocument,
  );
}

export function initCharacters() {
  $('fmt-characters').addEventListener('mousedown', (e) => e.preventDefault());
  $('fmt-characters').addEventListener('click', charactersMenu);
}
