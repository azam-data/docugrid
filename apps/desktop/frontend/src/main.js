// App shell: workspaces, top bar, Trust Banner, protection modals, preview.
import { call, callInOrder, settled, appInfo } from './ipc.js';
import { $, h, fill, show, openModal, closeModal, svgUrl, toast, placeNear, hideOnOutsideClick, popMenu } from './dom.js';
import { store, on, emit, setState, absorb } from './store.js';
import { initEditor, setDocument, undo, redo, reloadDocument, editorCommands } from './editor.js';
import { initCalc, calcCommands, calcUndo, calcRedo } from './calc.js';
import { initData, startEditorPage } from './data.js';
import { trustBannerText, agentLine } from './trust.js';
import { initCharts } from './charts.js';
import { initChartsPanel } from './chartspanel.js';
import { initDocTables } from './doctables.js';
import { initPasting } from './pasting.js';
import { findStep, initFind, openFind } from './find.js';
import { initGoTo, openGoTo } from './goto.js';
import { initCommandSearch, openCommandSearch } from './commandsearch.js';
import { initStatusBar } from './statusbar.js';
import { initProofing, nextIssue } from './proofing.js';
import { initQuickEdit, toCase } from './quickedit.js';
import { initOwnStyles } from './ownstyles.js';
import { initParagraph } from './paragraph.js';
import { initRuler } from './ruler.js';
import { initUnits } from './units.js';
import { initCharacters } from './characters.js';
import { initLists } from './lists.js';
import { initSymbols } from './symbols.js';
import { initEquationBox } from './equationbox.js';
import { initChanges } from './changes.js';
import { initHidden, toggleHidden } from './hidden.js';
import { initAutoCorrect } from './autocorrect.js';
import { askWriting } from './writing.js';
import { initOutline } from './outline.js';
import { initPublish } from './publish.js';
import { initRibbon, fit as fitRibbon } from './ribbon.js';
import { initBlockTabs } from './blocktabs.js';
import { initCanvas } from './canvasedit.js';
import { initFrameTab } from './frametab.js';
import { initSidebarTab } from './sidebartab.js';
import { initFrameLists } from './framelists.js';
import { fontGroups } from './fontlist.js';
import { initHelp } from './help.js';
import { initRecent } from './recent.js';
import { initVersions, openVersions } from './versions.js';
import { initSafety, openRecovery, tellRecovered, autosaveOn, toggleAutosave } from './safety.js';
import { initSampleFigures } from './samplefigures.js';
import { initTemplates, openTemplates } from './templates.js';
import { openDetails } from './details.js';
import { openSettings } from './settings.js';
import { askScope } from './lookscope.js';
import { changeTheme } from './themechange.js';
import { initDocuments, showDocuments } from './documents.js';
import { fileTitle } from './documentsmodel.js';
import { initThumbs } from './thumbs.js';
import { initComments, newComment } from './comments.js';
import { initReview } from './review.js';
import { initTracking, toggleTracking } from './tracking.js';
import { initUserName } from './username.js';
import { initPageEditor, editorMode, setEditorMode, focusDocument } from './pageedit.js';

// ---------------------------------------------------------------- workspaces

const VIEWS = ['document', 'calc', 'charts', 'data', 'publish'];
// Undo takes back the last change to the file, whatever it was. In Calc and
// the Charts panel it is the last one to Calc or a chart.
const calcHistory = () => store.workspace === 'calc' || store.workspace === 'charts';

export function showWorkspace(name) {
  if (!VIEWS.includes(name)) return;
  store.workspace = name;
  for (const v of VIEWS) {
    $(`view-${v}`).classList.toggle('active', v === name);
    const rail = $(`rail-${v}`);
    rail.classList.toggle('active', v === name);
    rail.setAttribute('aria-pressed', String(v === name));
  }
  emit('workspace', name);
  if (name === 'document') focusDocument();
}

on('show-workspace', showWorkspace);
on('go-to-block', (id) => {
  // The pages can't jump to a block yet: the classic editor can.
  if (editorMode() === 'pages') setEditorMode('classic');
  if (!editorCommands.goToBlock(id)) toast('That part of the document is not there any more.');
});
on('insert-table', (name) => {
  showWorkspace('document');
  editorCommands.table(name);
});

// ---------------------------------------------------------------- chrome state

function renderState(s) {
  $('doc-file-name').textContent = `${s.dirty ? '● ' : ''}${fileTitle(s)}`;
  $('doc-file-name').title = s.dirty ? 'Unsaved changes' : 'All changes saved';
  document.title = `${s.title} · DocuGrid`;

  const lock = $('btn-lock-badge');
  lock.classList.toggle('encrypted', s.protected);
  $('lock-label').textContent = s.protected ? (s.keyfile ? 'Protected + keyfile' : 'Protected') : 'Not protected';

  const inCalc = calcHistory();
  const undoLabel = inCalc ? s.calc_undo_label : s.undo_label;
  const redoLabel = inCalc ? s.calc_redo_label : s.redo_label;
  $('btn-undo').disabled = inCalc ? !undoLabel : !s.can_undo;
  $('btn-undo').title = undoLabel ? `Undo ${undoLabel} (Ctrl+Z)` : 'Nothing to undo';
  $('btn-redo').disabled = inCalc ? !redoLabel : !s.can_redo;
  $('btn-redo').title = redoLabel ? `Redo ${redoLabel} (Ctrl+Y)` : 'Nothing to redo';

  const pending = s.trust_pending.filter((f) => !f.approved);
  show($('trust-banner'), pending.length > 0);
  $('trust-banner-text').textContent = trustBannerText(pending);
  $('btn-refresh-data').disabled = pending.length > 0;
  $('btn-refresh-data').title = pending.length ? 'Allow the linked files and SQL views first (Trust Banner)' : 'Refresh every table fed by a linked file';

  const broken = s.broken.length;
  $('broken-count').textContent = broken ? `${broken} to fix before export` : '';
  show($('broken-count'), broken > 0);
}

on('state', renderState);
on('workspace', () => store.state && renderState(store.state));

// ---------------------------------------------------------------- modals

function confirmDiscard(message) {
  return new Promise((resolve) => {
    $('confirm-text').textContent = message;
    openModal('modal-confirm');
    const done = (ok) => {
      closeModal('modal-confirm');
      resolve(ok);
    };
    $('confirm-ok').onclick = () => done(true);
    $('confirm-cancel').onclick = () => done(false);
  });
}

// ---------------------------------------------------------------- file commands

/** One font box: its first choice, then the bundled and PC fonts. */
function fontBox(el, first, current) {
  fill(
    el,
    h('option', { value: '' }, first),
    fontGroups(store.fonts, current).map((g) =>
      h(
        'optgroup',
        { label: g.label },
        g.options.map((o) => h('option', { value: o.value, title: o.title, disabled: o.disabled || null }, o.label)),
      ),
    ),
  );
  el.value = current || '';
}

/** Fills the Font and Document font boxes; the document's own font is kept
 * even when this PC lacks it. */
function fillFonts() {
  if (!store.fonts) return;
  const docFont = (store.state && store.state.type_look && store.state.type_look.font) || '';
  fontBox($('fmt-font'), 'Document font', $('fmt-font').value);
  fontBox($('doc-font'), 'Noto Sans', docFont);
}

on('state', (s) => {
  const want = (s.type_look && s.type_look.font) || '';
  if (store.fonts && $('doc-font').value !== want) fillFonts();
});

async function handleDocumentAnswer(r) {
  if (r.kind === 'document') {
    store.pills.clear();
    setState(r.state);
    setDocument(r.document, r.cursor);
    emit('document-loaded');
    if (store.workspace === 'document') focusDocument();
    tellRecovered(r.state);
  } else if (r.kind === 'needs_unlock') {
    $('unlock-file').textContent = r.file_name;
    $('unlock-pass').value = '';
    $('unlock-keyfile').checked = false;
    $('unlock-error').textContent = '';
    openModal('modal-unlock');
  } else if (r.kind === 'error') {
    toast(r.message, 'error');
  }
}

async function newDocument() {
  await settled();
  const discard = !!store.state?.dirty;
  if (discard && !(await confirmDiscard('Start a new report? Unsaved changes in this one will be lost.'))) return;
  handleDocumentAnswer(await callInOrder('new_document', { discard_unsaved: discard }));
}

/** Opens a report chosen in the dialog, or by `cmd` the one with `id` on
 * the recent list or among the recovery copies. */
async function openDocument(cmd = 'open_document', id = null) {
  await settled();
  const discard = !!store.state?.dirty;
  if (discard && !(await confirmDiscard('Open another report? Unsaved changes in this one will be lost.'))) return;
  handleDocumentAnswer(await callInOrder(cmd, { ...(id && { id }), discard_unsaved: discard }));
}

on('open-recent', (id) => openDocument('open_recent', id));
on('open-recovered', (id) => openDocument('recover', id));
on('open-answer', handleDocumentAnswer);

function openDocumentsPanel() {
  showWorkspace('document');
  showDocuments();
}

/** The File menu's lines: name, what it does, tip. */
const fileItems = () => [
  ['Print…', () => emit('print'), 'The open document, from Windows’ print dialog: printer, pages and copies. A group prints from its menu in the Documents panel'],
  ['Mail merge…', () => emit('mail-merge'), 'The open document once for each row of a Calc table, such as a letter to each branch: as a file each, as one file, or printed'],
  ['Documents in this file', openDocumentsPanel, 'Several documents in one file, in groups: they share its tables, charts and look'],
  ['Document details…', openDetails, 'Title, author, subject and keywords, for the PDF and the Word copy'],
  ['Document settings…', openSettings, 'Values such as the period, that views, formulas and live values read to give this document its own numbers'],
  [`${autosaveOn() ? '✓ ' : ''}Autosave`, toggleAutosave, 'Save reports that have a file by themselves, every few minutes'],
  ['Version history…', openVersions, 'Earlier versions kept in the file: compare them, or go back to one'],
  ['Recovered reports…', () => openRecovery(), 'Unsaved changes kept from when DocuGrid closed unexpectedly'],
];

/** The File menu, under its button. */
function fileMenu(button) {
  const box = button.getBoundingClientRect();
  popMenu(fileItems(), box.left, box.bottom + 4, 'File');
}

/** What the search box finds beside the ribbon's commands: the top bar, the
 * File menu and the panels. */
function shellCommands() {
  const bar = ['btn-new', 'btn-from-template', 'btn-open', 'btn-recent', 'btn-save', 'btn-save-as', 'btn-quick-export'].map((id) => {
    const el = $(id);
    return { label: el.textContent.replace(' ▾', ''), tip: el.title, where: 'Top bar', also: el.dataset.also, el, run: () => el.click() };
  });
  const file = fileItems().map(([label, run, tip]) => ({ label: label.replace('✓ ', ''), tip, where: 'File', run }));
  const panels = VIEWS.map((v) => ({ label: $(`rail-${v}`).dataset.tooltip, tip: 'Open this panel', where: 'Panel', run: () => showWorkspace(v) }));
  return [...bar, ...file, ...panels];
}

async function fromTemplate() {
  await settled();
  const discard = !!store.state?.dirty;
  if (discard && !(await confirmDiscard('Start a new report from a template? Unsaved changes in this one will be lost.'))) return;
  openTemplates(null, undefined, discard);
}

async function unlock() {
  const btn = $('unlock-ok');
  btn.disabled = true;
  $('unlock-error').textContent = 'Unlocking…';
  const r = await callInOrder('unlock', { passphrase: $('unlock-pass').value, keyfile: $('unlock-keyfile').checked });
  btn.disabled = false;
  if (r.kind === 'document') {
    $('unlock-pass').value = '';
    closeModal('modal-unlock');
    handleDocumentAnswer(r);
  } else if (r.kind === 'cancelled') {
    $('unlock-error').textContent = 'No keyfile was chosen.';
  } else {
    $('unlock-error').textContent = r.message || 'That did not unlock the file.';
  }
}

async function save(as = false) {
  await settled();
  const r = await callInOrder(as ? 'save_as' : 'save');
  if (r.kind === 'saved') {
    setState(r.state);
    toast(`Saved ${r.file_name}`);
  } else if (r.kind === 'error') toast(r.message, 'error');
}

async function refreshAll() {
  const btn = $('btn-refresh-data');
  btn.disabled = true;
  const r = await callInOrder('refresh_all');
  btn.disabled = false;
  if (r.kind === 'error') toast(r.message, 'error');
  else {
    absorb(r);
    toast('Linked data refreshed.');
    emit('calc-changed');
    emit('data-changed');
    reloadDocument();
  }
}

// ---------------------------------------------------------------- trust


function openTrust() {
  const s = store.state;
  if (!s) return;
  fill(
    $('trust-list'),
    s.trust_pending.map((f) =>
      h(
        'div',
        { class: 'layer-check-row' },
        h(
          'div',
          { class: 'trust-item' },
          h('strong', null, f.display_name),
          f.sql == null
            ? h('div', { class: 'mono muted' }, f.file_name)
            : h('div', null, h('div', { class: 'muted' }, 'Saved SQL view. It runs this query:'), h('pre', { class: 'trust-sql mono' }, f.sql)),
        ),
        f.approved
          ? h('span', { class: 'muted' }, 'Allowed')
          : h(
              'button',
              {
                class: 'btn-subtle',
                type: 'button',
                onclick: async () => {
                  absorb(await call('trust_approve', { source: f.source }));
                  openTrust();
                  emit('data-changed');
                },
              },
              'Allow',
            ),
      ),
    ),
  );
  openModal('modal-trust');
}

async function approveAll() {
  absorb(await call('trust_approve_all'));
  closeModal('modal-trust');
  emit('data-changed');
  toast('Allowed for this session.');
}

// ---------------------------------------------------------------- protection

let strengthTimer = 0;
async function checkStrength() {
  const pass = $('pq-passphrase').value;
  const fillBar = $('entropy-fill');
  const msg = $('entropy-msg');
  if (!pass) {
    fillBar.style.width = '0%';
    msg.textContent = 'At least 80 bits. A generated 8-word passphrase is easiest.';
    $('btn-apply-pq').disabled = true;
    return;
  }
  const r = await call('passphrase_strength', { passphrase: pass });
  if (r.kind !== 'strength') {
    msg.textContent = r.message || '';
    $('btn-apply-pq').disabled = true;
    return;
  }
  fillBar.style.width = `${Math.min(100, Math.round((r.bits / 100) * 100))}%`;
  fillBar.classList.toggle('ok', r.acceptable);
  msg.textContent = r.acceptable ? `Strong enough (${r.bits} bits).` : `${r.bits} bits. ${r.feedback.join(' ')}`;
  $('btn-apply-pq').disabled = !r.acceptable;
}

function openProtect() {
  $('pq-passphrase').value = '';
  $('pq-keyfile').checked = false;
  $('pq-reveal').checked = false;
  $('pq-passphrase').type = 'password';
  checkStrength();
  openModal('modal-protect');
}

async function applyProtect() {
  const r = await callInOrder('protect', { passphrase: $('pq-passphrase').value, keyfile: $('pq-keyfile').checked });
  if (r.kind === 'error') {
    $('entropy-msg').textContent = r.message;
    return;
  }
  if (r.kind === 'cancelled') {
    $('entropy-msg').textContent = 'No keyfile location was chosen, so nothing changed.';
    return;
  }
  $('pq-passphrase').value = '';
  absorb(r);
  closeModal('modal-protect');
  toast('Protection is on from the next save. Keep the passphrase somewhere safe: it cannot be recovered.');
}

// A worker's sandbox, in words (part 4b-6c; render worker in part 6-1).
// `relaxed` lists settings an older Windows refused and that were left out.
function workerLine(name, isolation, relaxed = []) {
  const left = relaxed.length ? ` (this Windows version refused, so left out: ${relaxed.join(', ')})` : '';
  switch (isolation) {
    case 'app_container':
      return `✓ ${name} sandboxed: no network, no access to your files${left}`;
    case 'low_integrity':
      return `! ${name} sandboxed, but Windows refused the stronger lockdown: it cannot change your files, but can read them${left}`;
    case 'none':
      return `✕ ${name} not sandboxed (development build)`;
    case 'in_app':
      return `– ${name}: layout runs inside the app`;
    case 'not_started':
      return `✕ ${name} could not start`;
    default:
      return `– ${name} not started yet`;
  }
}

async function openSecurity(anchor) {
  const r = await call('security');
  if (r.kind !== 'security') return;
  const yes = (b) => (b ? '✓' : '✕');
  fill(
    $('security-list'),
    h('div', null, `${yes(r.protected)} File protection${r.keyfile ? ' with keyfile' : ''}`),
    h('div', null, `${yes(r.crash_dumps_blocked)} Crash dumps blocked`),
    h('div', null, `${yes(r.memory_locked)} Keys locked in memory`),
    h('div', null, workerLine('Data worker', r.data_worker_isolation, r.data_worker_relaxed)),
    h('div', null, workerLine('Render worker', r.render_worker_isolation, r.render_worker_relaxed)),
    h('div', null, `${yes(r.trust_pending === 0)} Linked files ${r.trust_pending ? `waiting: ${r.trust_pending}` : 'allowed or none'}`),
    h('div', null, agentLine(r.agent_actions, r.agent_last)),
  );
  show($('security-unprotect'), r.protected);
  show($('security-protect'), !r.protected);
  placeNear($('popover-security'), anchor.getBoundingClientRect());
  hideOnOutsideClick($('popover-security'));
}

// ---------------------------------------------------------------- split preview

let previewTimer = 0;
let previewUrls = [];
let previewBusy = false;
let previewAgain = false;

function previewOpen() {
  return !$('typst-pane').classList.contains('hidden');
}

function togglePreview(force) {
  const open = force === undefined ? !previewOpen() : force;
  show($('typst-pane'), open);
  $('btn-split-preview').classList.toggle('btn-active', open);
  if (open) refreshPreview();
}

async function refreshPreview() {
  if (!previewOpen()) return;
  if (previewBusy) {
    previewAgain = true;
    return;
  }
  previewBusy = true;
  await settled();
  const started = performance.now();
  const r = await call('preview', { max_pages: 3 });
  previewBusy = false;
  if (r.kind === 'preview') {
    for (const u of previewUrls) URL.revokeObjectURL(u);
    previewUrls = r.pages.map(svgUrl);
    fill(
      $('typst-preview-content'),
      previewUrls.map((u, i) => h('img', { class: 'a4-sheet preview-page', src: u, alt: `Page ${i + 1}` })),
      r.page_count > r.pages.length ? h('div', { class: 'muted preview-more' }, `${r.page_count - r.pages.length} more pages in the PDF`) : null,
      r.warnings.map((w) => h('div', { class: 'preview-warning' }, w)),
    );
    $('preview-time').textContent = `${Math.round(performance.now() - started)} ms · ${r.page_count} pages`;
  } else if (r.kind === 'error') {
    fill($('typst-preview-content'), h('div', { class: 'preview-warning' }, r.message));
  }
  if (previewAgain) {
    previewAgain = false;
    refreshPreview();
  }
}

on('calc-changed', () => {
  window.clearTimeout(previewTimer);
  previewTimer = window.setTimeout(refreshPreview, 900);
});
on('document-changed', () => {
  window.clearTimeout(previewTimer);
  previewTimer = window.setTimeout(refreshPreview, 900);
});

// ---------------------------------------------------------------- start

function bind(id, fn) {
  $(id).addEventListener('click', fn);
}

function shortcuts(e) {
  const mod = e.ctrlKey || e.metaKey;
  if (e.key === 'F3' && !mod && !e.altKey && store.workspace === 'document') {
    e.preventDefault();
    // As in Word, Shift+F3 changes case, unless the find bar is open.
    if (e.shiftKey && $('find-bar').classList.contains('hidden')) toCase();
    else findStep(e.shiftKey, !e.target.closest('#find-bar'));
    return;
  }
  if (e.key === 'F7' && !mod && !e.altKey && !e.shiftKey && store.workspace === 'document') {
    e.preventDefault();
    nextIssue();
    return;
  }
  const k = e.key.toLowerCase();
  if (k === 'q' && e.altKey && !mod && !e.shiftKey) {
    e.preventDefault();
    openCommandSearch();
    return;
  }
  if (!mod) return;
  if (k === 's') {
    e.preventDefault();
    save(e.shiftKey);
  } else if (k === 'o') {
    e.preventDefault();
    openDocument();
  } else if (k === 'n') {
    e.preventDefault();
    newDocument();
  } else if ((k === 'f' || k === 'h') && !e.shiftKey && !e.altKey && store.workspace === 'document') {
    e.preventDefault();
    openFind(k === 'h');
  } else if (k === 'g' && !e.shiftKey && !e.altKey) {
    // In Calc to the name box, as in Excel.
    e.preventDefault();
    if (store.workspace === 'document') openGoTo();
    else if (store.workspace === 'calc') calcCommands.goToNameBox();
  } else if (k === 'm' && e.altKey && !e.shiftKey && !e.getModifierState('AltGraph') && store.workspace === 'document') {
    e.preventDefault();
    newComment();
  } else if (k === 'r') {
    // Align right in the text; anywhere else it must not load the window
    // again.
    e.preventDefault();
  } else if (k === 'e' && e.shiftKey && !e.altKey && store.workspace === 'document') {
    e.preventDefault();
    toggleTracking();
  } else if (e.shiftKey && !e.altKey && e.code === 'Digit8' && store.workspace === 'document') {
    e.preventDefault();
    toggleHidden();
  } else if (k === 'p') {
    // Printing from the web view is not offered: the split preview shows
    // the real pages and Publish makes the PDF.
    e.preventDefault();
    if (store.workspace !== 'document') showWorkspace('document');
    togglePreview(true);
  } else if ((k === 'z' || k === 'y') && !calcHistory() && !e.target.closest('.pm-editor, #page-editor, input, textarea')) {
    e.preventDefault();
    if (k === 'y' || e.shiftKey) redo();
    else undo();
  } else if ((k === 'z' || k === 'y') && store.workspace === 'charts' && !e.target.closest('input, textarea')) {
    e.preventDefault();
    if (k === 'y' || e.shiftKey) calcRedo();
    else calcUndo();
  }
}

async function start() {
  // Files dropped on the window must never open in the web view.
  window.addEventListener('dragover', (e) => e.preventDefault());
  window.addEventListener('drop', (e) => e.preventDefault());
  document.addEventListener('keydown', shortcuts);

  for (const v of VIEWS) bind(`rail-${v}`, () => showWorkspace(v));
  bind('btn-new', newDocument);
  bind('btn-open', () => openDocument());
  bind('btn-from-template', fromTemplate);
  bind('btn-save', () => save(false));
  bind('btn-save-as', () => save(true));
  bind('btn-file-menu', (e) => fileMenu(e.currentTarget));
  bind('btn-undo', () => (calcHistory() ? calcUndo() : undo()));
  bind('btn-redo', () => (calcHistory() ? calcRedo() : redo()));
  bind('btn-refresh-data', refreshAll);
  bind('btn-quick-export', () => {
    showWorkspace('publish');
    emit('quick-export');
  });
  bind('btn-theme', () => {
    const dark = document.documentElement.dataset.theme !== 'dark';
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  });
  bind('btn-security', (e) => openSecurity(e.currentTarget));
  bind('btn-lock-badge', (e) => openSecurity(e.currentTarget));
  bind('security-protect', () => {
    show($('popover-security'), false);
    openProtect();
  });
  bind('security-unprotect', async () => {
    show($('popover-security'), false);
    absorb(await callInOrder('unprotect'));
    toast('Protection is off from the next save.');
  });
  bind('btn-trust-review', openTrust);
  bind('trust-approve-all', approveAll);
  bind('trust-close', () => closeModal('modal-trust'));
  bind('unlock-ok', unlock);
  bind('unlock-cancel', async () => {
    $('unlock-pass').value = '';
    closeModal('modal-unlock');
    absorb(await call('cancel_unlock'));
  });
  $('unlock-pass').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') unlock();
  });
  $('pq-passphrase').addEventListener('input', () => {
    window.clearTimeout(strengthTimer);
    strengthTimer = window.setTimeout(checkStrength, 200);
  });
  $('pq-reveal').addEventListener('change', (e) => {
    $('pq-passphrase').type = e.target.checked ? 'text' : 'password';
  });
  bind('pq-generate', async () => {
    const r = await call('generate_passphrase');
    if (r.kind === 'passphrase') {
      $('pq-passphrase').value = r.passphrase;
      $('pq-passphrase').type = 'text';
      $('pq-reveal').checked = true;
      checkStrength();
    }
  });
  bind('btn-apply-pq', applyProtect);
  bind('pq-cancel', () => {
    $('pq-passphrase').value = '';
    closeModal('modal-protect');
  });
  bind('btn-split-preview', () => togglePreview());
  bind('preview-close', () => togglePreview(false));
  for (const el of document.querySelectorAll('[data-close]')) {
    el.addEventListener('click', () => closeModal(el.dataset.close));
  }
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    for (const m of document.querySelectorAll('.floating-popover:not(.hidden)')) show(m, false);
  });

  initEditor();
  initCalc();
  initData();
  initCharts();
  initChartsPanel();
  initDocTables();
  initPasting();
  initOutline();
  initPublish();
  initRibbon();
  initHelp();
  initFind();
  initGoTo();
  initCommandSearch(shellCommands);
  initStatusBar();
  initPageEditor();
  initBlockTabs();
  initCanvas();
  initFrameTab();
  initSidebarTab();
  initFrameLists();
  initThumbs();
  initDocuments();
  initProofing();
  initAutoCorrect();
  initQuickEdit();
  initParagraph();
  initOwnStyles();
  initUnits();
  initRuler();
  initCharacters();
  initLists();
  initSymbols();
  initEquationBox();
  initHidden();
  initRecent();
  initTemplates();
  initSampleFigures();
  initSafety();
  initVersions();
  initUserName();
  initComments();
  initTracking();
  initChanges();
  initReview();
  askWriting('writing_settings');

  const info = await appInfo();
  if (info) $('app-version').textContent = `v${info.version}`;
  const fonts = await call('fonts');
  if (fonts.kind === 'fonts') {
    store.fonts = fonts;
    fillFonts();
    fitRibbon();
  }
  $('doc-font').addEventListener('change', async (e) => {
    const font = e.target.value || null;
    const scope = await askScope(e.target);
    const done = scope && (await changeTheme('set_document_font', { font, scope }, 'The font could not be changed.'));
    if (!done) fillFonts();
  });
  handleDocumentAnswer(await call('document'));
  openRecovery(false);
  // The window is closing with unsaved changes: ask, and close only on yes.
  let askingClose = false;
  globalThis.__dgAskClose = async () => {
    if (askingClose) return;
    askingClose = true;
    try {
      if (await confirmDiscard('Close DocuGrid? Unsaved changes in this report will be lost.')) await call('close_window');
    } finally {
      askingClose = false;
    }
  };
  // A pop-out editor window changed data: reload the Data panel and title.
  globalThis.__dgRefresh = async () => {
    absorb(await call('state'));
    emit('data-changed');
  };
}

/**
 * A pop-out editor window (part 4b-7c): the same page, showing only the SQL
 * Editor or the Steps Editor. The desktop shell lets it send only the data
 * requests its editor needs.
 */
async function startEditorWindow(editor) {
  window.addEventListener('dragover', (e) => e.preventDefault());
  window.addEventListener('drop', (e) => e.preventDefault());
  document.body.classList.add('editor-window');
  document.title = editor.kind === 'steps' ? 'Steps Editor · DocuGrid' : 'SQL Editor · DocuGrid';
  await startEditorPage(editor.kind === 'steps' ? 'steps' : 'sql', editor.pipeline);
}

const editorWindow = globalThis.__DG_EDITOR__;
if (editorWindow) startEditorWindow(editorWindow);
else start();
