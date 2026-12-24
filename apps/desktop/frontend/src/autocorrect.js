// AutoCorrect (Phase 11 part 5): curly quotes, dashes and the user's own
// replacements, made as the letters are typed on the pages or in the
// classic editor. A correction is an undo step of its own, so Ctrl+Z right
// after it gives back what was typed. What to change is worked out in
// `autocorrectmodel.js`.
import { $, toast } from './dom.js';
import { on } from './store.js';
import { call } from './ipc.js';
import { reportTyping } from './editor.js';
import { dialog } from './calc.js';
import { askWriting } from './writing.js';
import { LOOK_BACK, corrections, replacementLines, replacementsFrom } from './autocorrectmodel.js';

/** The user's settings; nothing is corrected until they are here. */
let settings = { quotes: false, dashes: false, replacements: [] };

/** Letters were typed, or (a line end) Enter comes next. */
function correct(typed) {
  const { text, arabic } = reportTyping.before(LOOK_BACK);
  // The line end is not in the text yet.
  const seen = typed === '\n' ? `${text}\n` : text;
  const changes = corrections(seen, settings, arabic);
  if (!changes.length) return;
  reportTyping.correct(
    changes.map(({ start, end, put }) => ({ back: text.length - start, length: end - start, put })),
    'AutoCorrect',
  );
}

/** The settings, with the user's replacements to look through, add to and
 * take out; `add` (`{ typed, put }`) is put at the end to finish. */
export async function editAutoCorrect(add = null) {
  const now = await call('writing_settings');
  if (now.kind !== 'writing_settings') return;
  const lines = replacementLines(add ? [...now.replacements, add] : now.replacements);
  dialog(
    'AutoCorrect',
    'Changes made while you type in the text of a report, in every report. Press Ctrl+Z right after one to take it back.',
    [
      { id: 'quotes', label: 'Curly quotes: "rate" becomes “rate”', type: 'checkbox', value: now.quotes },
      { id: 'dashes', label: 'Dashes: a - b becomes a – b, and a--b becomes a—b', type: 'checkbox', value: now.dashes },
      {
        id: 'replacements',
        label: 'My replacements, one on each line: what you type = what to put in its place',
        type: 'textarea',
        value: lines,
        placeholder: 'bb = Bangladesh Bank',
      },
    ],
    'Save',
    ({ quotes, dashes, replacements }) => {
      const read = replacementsFrom(replacements);
      if (read.bad) {
        toast(`This line needs text on both sides of an = sign: ${read.bad}`, 'error');
        return false;
      }
      return askWriting('set_writing_settings', { quotes, dashes, replacements: read.replacements });
    },
  );
  const box = $('cd-replacements');
  if (add) box.focus();
  box.setSelectionRange(box.value.length, box.value.length);
}

export function initAutoCorrect() {
  on('writing-settings', ({ quotes, dashes, replacements }) => {
    settings = { quotes, dashes, replacements };
  });
  on('typed', correct);
}
