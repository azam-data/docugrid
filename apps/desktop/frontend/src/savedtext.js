// Saved texts (Phase 11 part 6): standard paragraphs, such as a disclaimer,
// kept with the report under a name and put in from Insert > Saved text.
// The app core keeps them in the file (`save_text`, `remove_saved_text`, so
// Undo works); a template can bring its own.
import { h, popMenu, toast } from './dom.js';
import { absorb } from './store.js';
import { call, callInOrder } from './ipc.js';
import { editorView, insertBlocks } from './editor.js';
import { focusDocument, pagesText } from './pageedit.js';
import { dialog } from './calc.js';
import { blocksToSave } from './quickdoc.js';
import { hasText, previewOf, renameCommands } from './quickmodel.js';

/** The most letters in a name (the app core's limit). */
const MAX_NAME = 80;

async function savedTexts() {
  const r = await call('saved_texts');
  return r.kind === 'saved_texts' ? r.texts : [];
}

/** Changes the saved texts, as one undo step; true when it was done. */
async function editTexts(label, commands) {
  const r = await callInOrder('edit', { label, commands });
  if (r.kind === 'error') {
    toast(r.message, 'error');
    return false;
  }
  absorb(r);
  return true;
}

/** The Saved text button: the texts to put in, then what else to do. */
export async function savedTextMenu(button) {
  const box = button.getBoundingClientRect();
  const texts = await savedTexts();
  const items = texts.map((t) => [t.name, () => insertBlocks(t.blocks, 'Insert saved text'), previewOf(t.blocks, 200)]);
  popMenu(
    [
      ...(items.length ? items : ['Nothing saved in this report yet. Select a paragraph you use often and save it.']),
      null,
      ['Save the selected text…', () => saveSelection(texts), 'Keep the selected paragraphs, or the one at the cursor, under a name'],
      ['Rename or delete…', items.length ? () => manage(texts) : null],
    ],
    box.left,
    box.bottom + 4,
    'Saved text',
    focusDocument,
  );
}

async function saveSelection(texts) {
  const found = await pagesText.read(() => blocksToSave(editorView()));
  if (!found || !found.blocks.length) {
    toast(found?.left ? 'Tables, charts and pictures can’t be saved as text.' : 'Select the text to save first.');
    return;
  }
  const { blocks, left } = found;
  dialog(
    'Save text',
    h('p', null, `Kept in this report, to put in again from Insert > Saved text: “${previewOf(blocks)}”`, left ? ' The tables, charts and pictures selected are left out.' : ''),
    [
      { id: 'name', label: 'Name', value: previewOf(blocks, 40).replace(/…$/, '') },
      { id: 'replace', label: 'Replace the saved text of this name, if there is one', type: 'checkbox', value: false },
    ],
    'Save',
    async ({ name, replace }) => {
      const problem = nameProblem([name]) || (!replace && hasText(texts, name) && `There is a saved text called ${name} already.`);
      if (problem) {
        toast(problem, 'error');
        return false;
      }
      const done = await editTexts('Save text', [{ op: 'save_text', text: { name, blocks } }]);
      if (done) {
        toast(`Saved. Insert > Saved text puts “${name}” in.`);
        focusDocument();
      }
      return done;
    },
  );
}

function nameProblem(names) {
  if (names.some((n) => !n)) return 'Give it a name.';
  return names.some((n) => [...n].length > MAX_NAME) ? `A name has at most ${MAX_NAME} letters.` : null;
}

function manage(texts) {
  dialog(
    'Saved texts',
    'Change a name, or empty it to delete that text. What is in the report already stays.',
    texts.map((t, i) => ({ id: `text-${i}`, label: previewOf(t.blocks), value: t.name })),
    'Save',
    async (values) => {
      const names = texts.map((_, i) => values[`text-${i}`]);
      const { twice, commands } = renameCommands(texts, names);
      const problem = twice ? `Two saved texts can’t both be called ${twice}.` : nameProblem(names.filter(Boolean));
      if (problem) {
        toast(problem, 'error');
        return false;
      }
      const done = !commands.length || (await editTexts('Change saved texts', commands));
      if (done) focusDocument();
      return done;
    },
  );
}
