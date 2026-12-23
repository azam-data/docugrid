// Checking the writing while it is typed (Phase 11 part 5): underlines, the
// right-click menu and F7, on the pages and in the classic editor.
//
// The app core finds the issues; nothing is checked on a key, only once
// typing pauses. On the pages it checks what is on screen, as laid out
// (`live_proof`); in the classic editor the blocks that changed
// (`proofread`). An issue is `{ at, kind, text }`, a grammar one with
// `{ rule, message, fixes }` too; what the menu offers for each kind is in
// `KINDS`, and how it looks is the class `proof-<kind>`.
import { $, popMenu, toast } from './dom.js';
import { emit, on, setState, store } from './store.js';
import { askWriting } from './writing.js';
import { editAutoCorrect } from './autocorrect.js';
import { call, callInOrder, settled } from './ipc.js';
import { reloadDocument, reportFind, reportProof } from './editor.js';
import { editorMode, focusDocument, pagesFind, pagesProof, setTextMenu } from './pageedit.js';
import { closeFind } from './find.js';
import { dialog } from './calc.js';
import { fixLabel, inOrderOf, isBeingTyped, issueUnder, missingNote, nextInBlock, ruleLabel, wordsFrom } from './proofmodel.js';

/** How long typing must pause before the text is checked. */
const PAGES_AFTER_MS = 150;
const CLASSIC_AFTER_MS = 600;
/** F7 looks through the report from the caret on, this many blocks first,
 * then twice as many each time. */
const FIRST_BLOCKS = 10;
/** How long F7 may look before it says so. */
const PATIENCE_MS = 1500;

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
  /** The grammar rules the user turned off. */
  rulesOff: [],
  /** The grammar check has answered. The first time it takes a while to
   * start, so the spelling is shown before it. */
  grammarRuns: false,
  /** Where F7 went last, `{ key, spot, caret }`: the issue, where it is, and
   * where the caret was left. */
  last: null,
  /** F7 is looking for the next issue. */
  looking: false,
  noted: false,
};

/** Each kind of issue: what to put instead, what to say about it, and the
 * menu's other lines (`[label, run, title]`), given the first. */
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
  grammar: {
    title: 'Grammar',
    fixes: async (issue) => issue.fixes,
    note: (issue) => issue.message,
    more: ({ rule, text }) => [
      ['Ignore', () => askWriting('ignore_grammar', { rule, text }), 'Leave these words alone until DocuGrid closes'],
      [
        'Stop checking for this',
        () => askWriting('set_writing_settings', { rules_off: [...proof.rulesOff, rule] }),
        `Turn off "${ruleLabel(rule)}" in all your reports. Review > Checking options turns it on again.`,
      ],
    ],
  },
};

// ---------------------------------------------------------------- checking

/** Says once when something could not be checked. */
function noteMissing(missing) {
  const note = missingNote(missing);
  if (!note || proof.noted) return;
  proof.noted = true;
  toast(note, 'error');
}

async function checkPages(seq) {
  if (!proof.grammarRuns) await askPages(seq, true);
  if (seq === proof.seq) await askPages(seq, false);
}

async function askPages(seq, spellingOnly) {
  const r = await call('live_proof', { pages: pagesProof.pages(), spelling_only: spellingOnly });
  if (r.kind === 'live_proof' && !spellingOnly) proof.grammarRuns = true;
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
    if (!proof.grammarRuns) await askBlocks(changed, seq, true);
    await askBlocks(changed, seq, false);
  } else if (seq === proof.seq) markBlocks();
}

async function askBlocks(changed, seq, spellingOnly) {
  const r = await call('proofread', { blocks: changed.map((b) => b.id), spelling_only: spellingOnly });
  if (r.kind !== 'proofread') return;
  if (!spellingOnly) proof.grammarRuns = true;
  for (const { id, node } of changed) proof.blocks.set(id, { node, issues: [] });
  for (const issue of r.issues) proof.blocks.get(issue.at.block)?.issues.push(issue);
  noteMissing(r.missing);
  if (seq === proof.seq) markBlocks();
}

const markBlocks = () => reportProof.mark([...proof.blocks.values()].flatMap((b) => b.issues));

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
  proof.rulesOff = r.rules_off;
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

/** Which English is right, the grammar check, and the rules turned off. */
export async function editChecking() {
  const now = await call('writing_settings');
  if (now.kind !== 'writing_settings') return;
  dialog(
    'Checking options',
    'What DocuGrid checks in all your reports. Grammar is checked in English only.',
    [
      {
        id: 'english',
        label: 'English spelling',
        type: 'select',
        value: now.english,
        options: [
          ['both', 'British and American'],
          ['british', 'British only (organisation, colour)'],
          ['american', 'American only (organization, color)'],
        ],
      },
      { id: 'grammar', label: 'Check grammar', type: 'checkbox', value: now.grammar },
      ...now.rules_off.map((rule, i) => ({ id: `rule-${i}`, label: `Check again for: ${ruleLabel(rule)}`, type: 'checkbox', value: false })),
    ],
    'Save',
    (values) =>
      askWriting('set_writing_settings', {
        english: values.english,
        grammar: values.grammar,
        rules_off: now.rules_off.filter((_, i) => !values[`rule-${i}`]),
      }),
  );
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
  const lines = fixes.map((text) => [fixLabel(text), () => fix(issue, text), text ? `Change to ${text}` : 'Delete the underlined text']);
  const note = kind.note ? [kind.note(issue)] : [];
  if (!lines.length && !note.length) lines.push(['No suggestions', null]);
  popMenu([...note, ...lines, null, ...kind.more(issue, fixes)], x, y, `${kind.title}: ${issue.text}`, () => {
    closed();
    focusDocument();
  });
}

/** The issues in these blocks, in their order, underlined or not. */
async function issuesIn(blocks) {
  const r = await call('proofread', { blocks });
  if (r.kind !== 'proofread') return [];
  noteMissing(r.missing);
  return inOrderOf(blocks, r.issues);
}

/** The first issue after editor position `from` (or after the one named
 * `lastKey` there), round the end of the report, or null. It looks no
 * further than it must: grammar takes a while on a long report. */
async function issueAfter(from, lastKey) {
  const [here, ...others] = reportProof.blocksFrom(from);
  if (!here) return null;
  const first = await issuesIn([here]);
  const next = nextInBlock(reportFind.spots(first.map((i) => i.at)), first.map(keyOf), from, lastKey);
  if (next >= 0) return first[next];
  for (let many = FIRST_BLOCKS; others.length; many *= 2) {
    const [issue] = await issuesIn(others.splice(0, many));
    if (issue) return issue;
  }
  return first[0] ?? null;
}

const keyOf = (issue) => JSON.stringify([issue.at, issue.rule]);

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
  if (proof.looking) return;
  proof.looking = true;
  const slow = window.setTimeout(() => toast('Checking the report…'), PATIENCE_MS);
  try {
    await goToNext();
  } finally {
    window.clearTimeout(slow);
    proof.looking = false;
  }
}

async function goToNext() {
  if (store.workspace !== 'document') emit('show-workspace', 'document');
  closeFind();
  await settled();
  proof.noted = false;
  const pages = editorMode() === 'pages';
  const caret = pages ? await pagesFind.start() : reportFind.start();
  // The caret is still where the last one left it: go on from that one.
  const last = proof.last?.caret === caret ? proof.last : null;
  const issue = await issueAfter(last ? last.spot : caret, last?.key);
  if (!issue) {
    toast('No mistakes found.');
    return;
  }
  const { at } = issue;
  const spot = reportFind.spots([at])[0]?.from ?? caret;
  // On the pages, a footnote is only marked: the caret stays.
  proof.last = { key: keyOf(issue), spot, caret: pages && at.footnote !== undefined ? caret : spot };
  const marker = pages ? pagesFind : reportFind;
  marker.mark([at], 0, true);
  const box = await shownMark();
  openMenu(issue, box.left, box.bottom + 4, () => marker.mark([], -1, false));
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
