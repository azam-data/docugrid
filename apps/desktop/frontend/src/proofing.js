// Checking the writing while it is typed (Phase 11 part 5): underlines, the
// right-click menu and F7, on the pages and in the classic editor.
//
// The app core finds the issues; nothing is checked on a key, only once
// typing pauses. On the pages it checks what is on screen, as laid out
// (`live_proof`); in the classic editor the blocks that changed
// (`proofread`). An issue is `{ at, kind, text }`; what the menu offers for
// each kind is in `KINDS`, and how it looks is the class `proof-<kind>`.
import { $, popMenu, toast } from './dom.js';
import { emit, on, setState, store } from './store.js';
import { askWriting } from './writing.js';
import { editAutoCorrect } from './autocorrect.js';
import { call, callInOrder, settled } from './ipc.js';
import { reloadDocument, reportFind, reportProof } from './editor.js';
import { editorMode, focusDocument, pagesFind, pagesProof, setTextMenu } from './pageedit.js';
import { closeFind } from './find.js';
import { dialog } from './calc.js';
import { isBeingTyped, issueUnder, missingNote, nextIssueIndex, wordsFrom } from './proofmodel.js';

/** How long typing must pause before the text is checked. */
const PAGES_AFTER_MS = 150;
const CLASSIC_AFTER_MS = 600;

const proof = {
  /** Checks while typing (the user's setting, kept by the app core). */
  on: false,
  timer: 0,
  /** Bumped by each check, so a late answer is dropped. */
  seq: 0,
  /** On the pages: what was found on those on screen, and its boxes. */
  issues: [],
  marks: [],
  /** Whether the last drawing left out the word being typed. */
  heldBack: false,
  /** In the classic editor: each block as last checked, `{ node, issues }`. */
  blocks: new Map(),
  /** Where F7 went last (see `nextIssueIndex`). */
  last: null,
  noted: false,
};

/** Each kind of issue: spellings to use instead, and the menu's other
 * lines (`[label, run, title]`), given those. */
const KINDS = {
  spelling: {
    title: 'Spelling',
    async fixes(issue) {
      const r = await call('spelling_suggestions', { word: issue.text });
      return r.kind === 'suggestions' ? r.words : [];
    },
    more: (issue, [first = '']) => [
      ['Ignore all', () => learn(issue.text, false), 'Accept this word until DocuGrid closes'],
      ['Add to my dictionary', () => learn(issue.text, true), 'Accept this word in all your reports'],
      ['AutoCorrect…', () => editAutoCorrect({ typed: issue.text, put: first }), 'Change this word by itself whenever you type it'],
    ],
  },
};

// ---------------------------------------------------------------- checking

/** Says once when a dictionary is not there. */
function noteMissing(missing) {
  const note = missingNote(missing);
  if (!note || proof.noted) return;
  proof.noted = true;
  toast(note, 'error');
}

async function checkPages(seq) {
  const r = await call('live_proof', { pages: pagesProof.pages() });
  // No layout yet, or one that was stopped: the next one asks again.
  if (seq !== proof.seq || r.kind !== 'live_proof') return;
  proof.issues = r.issues;
  proof.marks = r.marks;
  drawPages();
  noteMissing(r.missing);
}

function drawPages() {
  const caret = pagesProof.typedAt();
  const held = proof.issues.map((issue) => isBeingTyped(issue, caret));
  proof.heldBack = held.includes(true);
  pagesProof.draw(
    proof.marks.filter((m) => !held[m.mark]),
    (m) => `live-proof proof-${proof.issues[m.mark].kind}`,
  );
}

async function checkClassic(seq) {
  // The last keys typed must be in the app core first.
  await settled();
  const changed = reportProof.changed(proof.blocks);
  if (changed.length) {
    const r = await call('proofread', { blocks: changed.map((b) => b.id) });
    if (r.kind !== 'proofread') return;
    for (const { id, node } of changed) proof.blocks.set(id, { node, issues: [] });
    for (const issue of r.issues) proof.blocks.get(issue.at.block)?.issues.push(issue);
    noteMissing(r.missing);
  }
  if (seq === proof.seq) reportProof.mark([...proof.blocks.values()].flatMap((b) => b.issues));
}

/** Checks what is on show once nothing has changed for `delay`. */
function checkSoon(delay) {
  window.clearTimeout(proof.timer);
  proof.seq += 1;
  const { seq } = proof;
  if (proof.on) proof.timer = window.setTimeout(() => (editorMode() === 'pages' ? checkPages(seq) : checkClassic(seq)), delay);
}

/** Checks everything again: the user's words or the setting changed. */
function startOver() {
  Object.assign(proof, { issues: [], marks: [], blocks: new Map() });
  if (!proof.on) {
    drawPages();
    reportProof.mark([]);
  }
  checkSoon(0);
}

// ---------------------------------------------------------------- settings

function takeSettings(r) {
  proof.on = r.spelling;
  $('btn-spelling').classList.toggle('btn-active', proof.on);
  $('btn-spelling').setAttribute('aria-pressed', String(proof.on));
  startOver();
}

const learn = (word, keep) => askWriting('learn_word', { word, keep });

/** The user's own words, to look through, add to and take out. */
export async function editWords() {
  const r = await call('writing_settings');
  if (r.kind !== 'writing_settings') return;
  dialog(
    'My dictionary',
    'Words DocuGrid accepts in all your reports, one on each line. A word in small letters is also accepted with capitals.',
    [{ id: 'words', label: 'Words', type: 'textarea', value: r.words.join('\n') }],
    'Save',
    ({ words }) => askWriting('set_writing_settings', { words: wordsFrom(words) }),
  );
  // The dialog selects its first box whole; the next key would clear it.
  const box = $('cd-words');
  box.setSelectionRange(box.value.length, box.value.length);
}

// ---------------------------------------------------------------- fixing

/** Puts `text` in place of the issue's, as one undo step. */
async function fix(issue, text) {
  const label = `${KINDS[issue.kind].title} change`;
  if (!reportProof.put(issue, text, label)) {
    // A caption's or footnote's text is not the editor's own.
    const r = await callInOrder('replace', { text: issue.text, with: text, match_case: true, at: issue.at });
    if (r.kind !== 'replaced' || !r.count) {
      toast(r.message || 'That text has changed since it was checked.');
      return;
    }
    setState(r.state);
    await reloadDocument();
  }
  pagesFind.changed();
}

/** The menu for an issue at screen point (`x`, `y`); `closed` runs when it
 * goes, whichever way. */
async function openMenu(issue, x, y, closed = () => {}) {
  const kind = KINDS[issue.kind];
  const fixes = await kind.fixes(issue);
  const lines = fixes.length ? fixes.map((text) => [text, () => fix(issue, text), `Change to ${text}`]) : [['No suggestions', null]];
  popMenu([...lines, null, ...kind.more(issue, fixes)], x, y, `${kind.title}: ${issue.text}`, () => {
    closed();
    focusDocument();
  });
}

/** Every issue in the report, whatever the setting. */
async function allIssues() {
  await settled();
  const r = await call('proofread');
  if (r.kind !== 'proofread') return [];
  proof.noted = false;
  noteMissing(r.missing);
  return r.issues;
}

/** Where the mark of the issue gone to is on screen. The pages may be laid
 * out first; pages that can't be laid out (a broken value, say) show no
 * mark, so the menu then opens at their corner. */
async function shownMark() {
  for (let i = 0; i < 50; i += 1) {
    const el = document.querySelector('#live-pages .live-mark.found-now, #editor .found-now');
    if (el) return el.getBoundingClientRect();
    await new Promise((done) => window.setTimeout(done, 20));
  }
  const { left, top } = $('page-editor').getBoundingClientRect();
  return { left, bottom: top };
}

/** F7: goes to the next issue after the caret, round the end of the
 * report, and opens its menu. */
export async function nextIssue() {
  if (store.workspace !== 'document') emit('show-workspace', 'document');
  closeFind();
  const issues = await allIssues();
  if (!issues.length) {
    toast('No spelling mistakes found.');
    return;
  }
  const pages = editorMode() === 'pages';
  const caret = pages ? await pagesFind.start() : reportFind.start();
  const spots = reportFind.spots(issues.map((i) => i.at));
  const keys = issues.map((i) => JSON.stringify(i.at));
  const next = nextIssueIndex(spots, keys, caret, proof.last);
  const { at } = issues[next];
  const spot = spots[next]?.from ?? caret;
  // On the pages, a footnote is only marked: the caret stays.
  proof.last = { key: keys[next], spot, caret: pages && at.footnote !== undefined ? caret : spot };
  const marker = pages ? pagesFind : reportFind;
  marker.mark([at], 0, true);
  const box = await shownMark();
  openMenu(issues[next], box.left, box.bottom + 4, () => marker.mark([], -1, false));
}

// ---------------------------------------------------------------- start

export function initProofing() {
  on('writing-settings', takeSettings);
  $('btn-spelling').addEventListener('click', () => askWriting('set_writing_settings', { spelling: !proof.on }));
  on('page-count', () => checkSoon(PAGES_AFTER_MS));
  on('pages-on-screen', () => checkSoon(PAGES_AFTER_MS));
  on('document-changed', () => {
    if (editorMode() === 'classic') checkSoon(CLASSIC_AFTER_MS);
  });
  on('editor-mode', (mode) => {
    if (mode === 'classic') checkSoon(0);
  });
  // The caret left the word being typed: it is marked now.
  on('selection-changed', () => {
    if (proof.heldBack && editorMode() === 'pages') drawPages();
  });
  setTextMenu((point, x, y) => {
    const issue = issueUnder(proof.issues, proof.marks, point);
    if (issue) openMenu(issue, x, y);
    return Boolean(issue);
  });
  $('editor').addEventListener('contextmenu', (e) => {
    const issue = reportProof.at(e.clientX, e.clientY);
    if (!issue) return;
    e.preventDefault();
    openMenu(issue, e.clientX, e.clientY);
  });
}
