// Pasting into the report, in the classic editor and on the pages: Ctrl+V
// keeps the formatting, and the Paste menu gives the other ways (the report's
// style, text only, a picture). The app core reads and cleans what was copied
// and puts it in (its `paste` command); this file takes it from the clipboard
// and offers to change a paste just made.
//
// DocuGrid can't read the clipboard by itself (the app's security policy):
// it sees what was copied only when the person presses Ctrl+V. So the Paste
// button asks how the next Ctrl+V should come in.
import { $, base64Of, popMenu, show, toast } from './dom.js';
import { on } from './store.js';
import { caretBox, reportPaste } from './editor.js';

/** The ways to paste: [mode, menu label, what it does]. */
const MODES = [
  ['keep', 'Keep the formatting', 'Fonts, sizes, colours and alignment come along, with tables and pictures (as Ctrl+V does)'],
  ['match', "Match the report's style", 'Headings, lists, tables, pictures, bold and italic stay; fonts and colours are the report\'s'],
  ['text', 'Text only', 'Plain text without tables or pictures (Ctrl+Shift+V)'],
  ['picture', 'As a picture', 'A picture of what was copied, when the other app gives one (Excel cells and charts, screenshots)'],
];
const labelOf = (mode) => MODES.find((m) => m[0] === mode)[1];

const pasting = {
  /** How the next paste comes in, chosen in the Paste menu, or null. */
  next: null,
  /** Ctrl+Shift+V is down: this paste is text only. */
  plain: false,
  /** The last paste, `{ clip, mode, done }`, while it can be changed. */
  last: null,
};

/** Runs a paste where the person works, and gives that editor the keyboard
 * back: the pages set their own (`setPasteRunner`). */
let runner = { run: (command) => command(), focus: () => reportPaste.focus() };

export function setPasteRunner(own) {
  runner = own;
}

// ---------------------------------------------------------------- reading the clipboard

/** What a paste event holds, read at once (it is gone after the event). */
export function readClip(data) {
  const image = Array.from(data.files || []).find((f) => /^image\/(png|jpeg)$/.test(f.type)) || null;
  return {
    html: data.getData('text/html'),
    text: data.getData('text/plain'),
    rtf: data.getData('text/rtf'),
    image,
    files: (data.files || []).length > 0,
  };
}

/** The way this paste comes in: Ctrl+Shift+V, the menu's choice, or with
 * its formatting. */
export function takeMode() {
  const mode = pasting.plain ? 'text' : pasting.next || 'keep';
  choose(null);
  return mode;
}

/** A clip as the core's `paste` takes it. The RTF, which can be big, goes
 * along only when the HTML names pictures that are in there, and the picture
 * when it may be what was copied. */
async function clipFor(clip, mode) {
  const { html, text, image } = clip;
  const inRtf = /\ssrc\s*=\s*["']?(?:file|cid):/i.test(html);
  const picture = image && (mode === 'picture' || !text);
  return {
    html,
    text,
    ...(inRtf && clip.rtf && { rtf: clip.rtf }),
    ...(picture && { picture_base64: base64Of(new Uint8Array(await image.arrayBuffer())) }),
  };
}

// ---------------------------------------------------------------- the paste, and changing it

/** Pastes `clip` where the cursor is, and offers the other ways when there
 * was more to it than text. */
export async function pasteHere(clip, mode) {
  if (clip.files && !clip.image && !clip.html && !clip.text) {
    toast('Only PNG and JPEG pictures can be pasted as files. Use Insert > Image, or link data files in the Data panel.');
    return;
  }
  const done = await reportPaste.insert(clipFor(clip, mode), mode);
  pasting.last = done && clip.html ? { clip, mode, done } : null;
  showOptions();
}

/** Takes the last paste back and pastes the same again another way. */
function pasteAgain(mode) {
  const { last } = pasting;
  pasting.last = null;
  showOptions();
  if (!last) return;
  runner.run(async () => {
    if (!(await reportPaste.takeBack(last.done))) return false;
    await pasteHere(last.clip, mode);
    return true;
  });
}

function showOptions() {
  if (pasting.last && !reportPaste.unchanged(pasting.last.done)) pasting.last = null;
  show($('paste-options'), pasting.last !== null);
}

/** The menu to change the paste just made. */
function changeMenu() {
  const { last } = pasting;
  if (!last) return;
  const box = $('paste-options').getBoundingClientRect();
  const item = ([mode, label, title]) => {
    if (mode === last.mode) return [`✓ ${label}`, null, 'This is how it came in'];
    if (mode === 'picture' && !last.clip.image) return [label, null, 'The app you copied from gave no picture of it'];
    return [label, () => pasteAgain(mode), title];
  };
  popMenu(MODES.map(item), box.left, box.top - 140, 'Change this paste');
}

// ---------------------------------------------------------------- the Paste button

/** Sets how the next paste comes in, with a note to press Ctrl+V; null
 * goes back to the usual way. */
function choose(mode) {
  pasting.next = mode;
  if (mode) $('paste-next-text').textContent = `${labelOf(mode)}: press Ctrl+V to paste`;
  show($('paste-next'), mode !== null);
  if (mode) runner.focus();
}

/** The Paste menu, under the ribbon button or at the caret. */
export function pasteMenu(target = null) {
  const box = target ? target.getBoundingClientRect() : caretBox();
  popMenu(MODES.map(([mode, label, title]) => [label, () => choose(mode), title]), box.left, box.bottom + 2, 'Paste');
}

function onKeyDown(e) {
  const key = e.key.toLowerCase();
  pasting.plain = (e.ctrlKey || e.metaKey) && e.shiftKey && key === 'v';
  if (e.key === 'Escape' && (pasting.next || pasting.last)) {
    choose(null);
    pasting.last = null;
    showOptions();
  }
  // Ctrl+Alt+V, as Word's Paste Special; not AltGr, which types letters.
  const inReport = e.target.closest && e.target.closest('#editor, #page-editor');
  if (inReport && e.ctrlKey && e.altKey && e.code === 'KeyV' && !e.getModifierState('AltGraph')) {
    e.preventDefault();
    e.stopPropagation();
    if (pasting.last) changeMenu();
    else pasteMenu();
  }
}

export function initPasting() {
  document.addEventListener('keydown', onKeyDown, true);
  document.addEventListener('keyup', () => (pasting.plain = false), true);
  // The classic editor; the pages take their own paste event (pageedit.js).
  $('editor').addEventListener(
    'paste',
    (e) => {
      // A paste into a box inside the editor (a caption) is that box's.
      if (!e.clipboardData || e.target.closest('input, textarea')) return;
      e.preventDefault();
      e.stopPropagation();
      pasteHere(readClip(e.clipboardData), takeMode());
    },
    true,
  );
  $('paste-options').addEventListener('click', changeMenu);
  $('paste-next-cancel').addEventListener('click', () => {
    choose(null);
    runner.focus();
  });
  on('document-changed', showOptions);
  on('document-loaded', showOptions);
  on('show-workspace', () => {
    choose(null);
    pasting.last = null;
    showOptions();
  });
}
