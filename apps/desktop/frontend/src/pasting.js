// Pasting into the report (Phase 11), in the classic editor and on the
// pages: Ctrl+V keeps the formatting, and the Paste menu gives the other
// ways (the report's style, text only, a picture). `paste.js` cleans what
// was copied; this file turns its tables and pictures into the report's own
// and offers to change a paste just made.
//
// DocuGrid can't read the clipboard by itself (the app's security policy):
// it sees what was copied only when the person presses Ctrl+V. So the Paste
// button asks how the next Ctrl+V should come in.
import { $, base64Of, popMenu, show, toast } from './dom.js';
import { absorb, on, store } from './store.js';
import { call } from './ipc.js';
import { cleanHtml, fillSlot, toHtml } from './paste.js';
import { rtfPictures } from './pastertf.js';
import { caretBox, columnWidthHere, rememberPicture, reportPaste } from './editor.js';
import { widthPercent } from './pagemath.js';

/** The ways to paste: [mode, menu label, what it does]. */
const MODES = [
  ['keep', 'Keep the formatting', 'Fonts, sizes, colours and alignment come along, with tables and pictures (as Ctrl+V does)'],
  ['match', "Match the report's style", 'Headings, lists, tables, pictures, bold and italic stay; fonts and colours are the report\'s'],
  ['text', 'Text only', 'Plain text without tables or pictures (Ctrl+Shift+V)'],
  ['picture', 'As a picture', 'A picture of what was copied, when the other app gives one (Excel cells and charts, screenshots)'],
];
const labelOf = (mode) => MODES.find((m) => m[0] === mode)[1];

/** Biggest picture sent to the app core, in base64 characters: one
 * request holds 32 MB. */
const MAX_PICTURE = 30 * 1024 * 1024;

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

/** Makes a clip ready to go in: `{ html }` or `{ text }`, with the new
 * Calc `tables` that the HTML shows. Null, with a note, when there is
 * nothing to paste that way. */
export async function preparePaste(clip, mode) {
  if (mode === 'picture') return clip.image ? pictureAlone(clip.image) : refuse(clip);
  if (mode === 'text') {
    const text = clip.text || (clip.html ? cleanHtml(clip.html).body.textContent.trim() : '');
    return text ? { text } : refuse(clip);
  }
  if (!clip.html) {
    if (clip.text) return { text: clip.text };
    return clip.image ? pictureAlone(clip.image) : refuse(clip);
  }
  const clean = cleanHtml(clip.html, { keep: mode === 'keep', embeds: true, fonts: usableFonts() });
  const { body, tables, pictures, left } = clean;
  // A picture copied in a web browser: its HTML is only a link to it.
  if (clip.image && !tables.length && !body.textContent.trim()) return pictureAlone(clip.image);
  takeRtfPictures(pictures, clip.rtf);
  for (const p of pictures) if (!(await placePicture(p))) left.other += 1;
  const names = tables.length ? await freeTableNames(tables.length) : [];
  tables.forEach((t, i) => fillSlot(t.slot, 'table', { table: names[i], layout: 'fit_margin', caption: [] }));
  tellWhatStayedOut(left);
  if (!body.textContent.trim() && !body.querySelector('[data-kind]')) return null;
  return { html: toHtml(body), tables: tables.map((t, i) => ({ name: names[i], header: t.header, cells: t.cells, merges: t.merges })) };
}

function refuse(clip) {
  if (clip.files && !clip.image) toast('Only PNG and JPEG pictures can be pasted as files. Use Insert > Image, or link data files in the Data panel.');
  else if (clip.html || clip.text) toast('The app you copied from gave no picture of it. Paste it another way, or take a screenshot and paste that.');
  else if (clip.image) toast('What you copied is a picture, with no text in it.');
  else toast('There is nothing to paste.');
  return null;
}

/** The fonts the report can use: bundled, or on this PC with a licence
 * that lets them into a PDF. */
function usableFonts() {
  const f = store.fonts || {};
  return new Set([...(f.families || []), ...(f.installed || []).filter((i) => i.embedding !== 'never').map((i) => i.family)]);
}

async function freeTableNames(count) {
  const ov = await call('calc_overview');
  if (ov.kind !== 'calc_overview') return Array.from({ length: count }, (_, i) => `Table${i + 1}`);
  store.overview = ov;
  const taken = new Set([...ov.tables, ...ov.names].map((t) => t.name.toLowerCase()));
  const names = [ov.next_table_name];
  const [, stem, first] = /^(.*?)(\d*)$/.exec(ov.next_table_name);
  for (let n = Number(first) + 1; names.length < count; n += 1) {
    if (!taken.has(`${stem}${n}`.toLowerCase())) names.push(`${stem}${n}`);
  }
  return names;
}

// ---------------------------------------------------------------- pictures

/** Gives the pictures that Word's HTML only names their bytes, from the
 * RTF of the same copy. Only when both hold as many: otherwise a picture
 * could land in another's place. */
function takeRtfPictures(pictures, rtf) {
  const wanted = pictures.filter((p) => !p.base64);
  if (!wanted.length || !rtf) return;
  const found = rtfPictures(rtf);
  if (found.length !== wanted.length) return;
  wanted.forEach((p, i) => {
    p.base64 = found[i] && found[i].base64;
  });
}

/** Imports a picture and puts it where it was in the text; false (and its
 * place goes) when it can't be. */
async function placePicture({ slot, base64, alt, width }) {
  const asset = await importPicture(base64);
  if (!asset) {
    fillSlot(slot);
    return false;
  }
  fillSlot(slot, 'image', imageAttrs(asset, alt, width));
  return true;
}

async function importPicture(base64) {
  if (!base64 || base64.length > MAX_PICTURE) return null;
  const r = await call('add_image', { data_base64: base64 });
  if (r.kind !== 'image') return null;
  rememberPicture(r);
  absorb(await call('state'));
  return r.asset;
}

/** An image block's attributes. A `width` in the copy (screen pixels, 96 to
 * the inch) becomes a share of the column. */
function imageAttrs(asset, alt = '', width = null) {
  const column = columnWidthHere();
  return { asset, alt, crop: null, width: width && column ? widthPercent(width * 0.75, column) : null, caption: [] };
}

async function pictureAlone(file) {
  const asset = await importPicture(base64Of(new Uint8Array(await file.arrayBuffer())));
  if (!asset) {
    toast('The picture could not be read. Save it as a PNG or JPEG file and use Insert > Image.', 'error');
    return null;
  }
  const body = document.implementation.createHTMLDocument('').createElement('div');
  const slot = body.appendChild(body.ownerDocument.createElement('div'));
  fillSlot(slot, 'image', imageAttrs(asset));
  return { html: toHtml(body) };
}

const count = (n, one) => (n === 1 ? `1 ${one} was` : `${n} ${one}s were`);

function tellWhatStayedOut({ web, other, tables }) {
  const notes = [];
  if (web) notes.push(`${count(web, 'picture')} left out: DocuGrid never downloads from the web. Copy the picture itself and paste it.`);
  if (other) notes.push(`${count(other, 'picture')} left out because the copy did not hold it in a usable form. Copy each one by itself and paste it.`);
  if (tables) notes.push(`${count(tables, 'table')} too big for one paste and came in as text. Link the file in the Data panel instead.`);
  if (notes.length) toast(notes.join(' '), 'error');
}

// ---------------------------------------------------------------- the paste, and changing it

/** Keeps a paste just made (`done`, from `reportPaste.insert`), and offers
 * the other ways when there was more to it than text. */
export function pasted(clip, mode, done) {
  pasting.last = done && clip.html ? { clip, mode, done } : null;
  showOptions();
}

/** The paste into the classic editor. */
async function pasteHere(clip, mode) {
  const ready = await preparePaste(clip, mode);
  if (ready) pasted(clip, mode, reportPaste.insert(ready));
  return ready !== null;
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
