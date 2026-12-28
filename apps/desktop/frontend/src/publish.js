// Publish workspace: preset, PDF layers, export checks, page preview, PDF
// and Word export, and printing.
import { call, callInOrder, settled } from './ipc.js';
import { $, h, fill, show, svgUrl, toast } from './dom.js';
import { store, on, emit } from './store.js';
import { initSignback, refreshReviews } from './signback.js';
import { MAIL_MERGE, THIS_DOCUMENT, contentsNote, exportChoices, groupRequest, isGroupChoice, keptChoice, printedLine } from './exportmodel.js';
import { initMailMerge, listMergeTables, mergeChoice, mergeRow, showMerge } from './mailmerge.js';
import { savedFilesLine } from './mailmergemodel.js';

let urls = [];
/** Counts the times the pages were asked for: only the last answer is shown. */
let drawing = 0;

function renderProblems() {
  const s = store.state;
  const box = $('publish-problems');
  if (!s || !s.broken.length) {
    fill(box, h('div', { class: 'ok-line' }, '✓ Every value, table, chart and picture resolves.'));
    return;
  }
  fill(
    box,
    h('div', { class: 'panel-label' }, `${s.broken.length} to fix before export`),
    s.broken.map((b) => h('div', { class: 'impact-item problem' }, b)),
  );
}

/** Layers the reader will see switched off when the PDF opens. */
function hiddenLayers() {
  if (!$('chk-layers').checked) return [];
  return [...document.querySelectorAll('#publish-layers input[data-layer]')]
    .filter((c) => !c.checked)
    .map((c) => c.dataset.layer);
}

function syncLayerBoxes() {
  const on = $('chk-layers').checked;
  for (const c of document.querySelectorAll('#publish-layers input[data-layer]')) c.disabled = !on;
}

const isGroup = () => isGroupChoice($('select-export-what').value);
const isMerge = () => $('select-export-what').value === MAIL_MERGE;

/** The report has changes that wait to be accepted or rejected; of a group's
 * other documents that isn't known here. */
const hasChanges = () => Boolean(store.state?.change_authors?.length) || isGroup();
const shownChanges = (box) => hasChanges() && $(box).checked;

/** The print shop's copy goes without sign-back marks. */
function syncPreset() {
  const shop = $('select-pdf-preset').value === 'print_shop';
  show($('print-shop-note'), shop);
  $('chk-signback-marks').disabled = shop;
}

// ---------------------------------------------------------------- what to export

/** The group to export, or none for the open document. */
const groupChoice = () =>
  groupRequest({
    name: $('select-export-what').value,
    title: $('inp-group-title').value,
    runOn: $('select-group-numbers').value === 'run_on',
    cover: $('chk-group-cover').checked,
    contents: $('chk-group-contents').checked,
  });

function syncWhat() {
  show($('publish-group'), isGroup());
  show($('publish-merge'), isMerge());
  show($('publish-changes'), hasChanges());
  $('inp-group-title').placeholder = $('select-export-what').value.trim();
  $('group-contents-note').textContent = contentsNote($('select-group-numbers').value === 'run_on');
  $('publish-pages-of').textContent = isGroup() ? 'The open document’s. The group is laid out when you export it.' : '';
}

/** Fills the list of what there is to export; `pick` one of it. */
async function listChoices(pick = $('select-export-what').value) {
  const several = store.state?.documents > 1;
  const r = several ? await callInOrder('documents') : { groups: [] };
  const choices = exportChoices(r.groups ?? [], await listMergeTables());
  show($('publish-what'), choices.length > 1);
  fill(
    $('select-export-what'),
    choices.map(([value, label]) => h('option', { value }, label)),
  );
  $('select-export-what').value = keptChoice(choices, pick);
  syncWhat();
}

/** Shows what was chosen, with its pages. */
async function changeWhat() {
  syncWhat();
  if (isMerge()) await showMerge();
  else await renderPages();
}

/** Opens the workspace to export `what`: a group's name, or a mail merge. */
async function publish(what) {
  emit('show-workspace', 'publish');
  subtab('pdf');
  await listChoices(what);
  if ($('select-export-what').value !== what) {
    toast('A mail merge takes its rows from a table. Make one in Tables & Calc first, with a row for each copy.', 'error');
    return;
  }
  if (isMerge()) await showMerge();
  $('select-export-what').focus();
}

// ---------------------------------------------------------------- pages and files

async function renderPages() {
  const mine = ++drawing;
  const canvas = $('pdf-preview-canvas');
  fill(canvas, h('div', { class: 'muted' }, 'Drawing pages…'));
  await settled();
  const r = await call('preview', { max_pages: 6, hidden_layers: hiddenLayers(), changes: shownChanges('chk-pdf-changes'), merge_row: isMerge() ? mergeRow() : null });
  if (mine !== drawing) return;
  for (const u of urls) URL.revokeObjectURL(u);
  urls = [];
  if (r.kind !== 'preview') {
    fill(canvas, h('div', { class: 'preview-warning' }, r.message || 'The pages could not be drawn.'));
    return;
  }
  urls = r.pages.map(svgUrl);
  fill(
    canvas,
    urls.map((u, i) => h('img', { class: 'a4-sheet preview-page', src: u, alt: `Page ${i + 1}` })),
    r.page_count > r.pages.length ? h('div', { class: 'muted preview-more' }, `${r.page_count} pages in all`) : null,
  );
}

/** Has the app core make what is chosen, a file or a print job, and says how
 * it went. `said` gives the line and the short message for its answers. */
async function make(button, cmd, options, said, { blocked, failed }) {
  const status = $('export-status');
  button.disabled = true;
  status.textContent = 'Checking the report…';
  fill($('publish-warnings'));
  await settled();
  const r = await callInOrder(cmd, { ...options(), group: groupChoice(), merge: isMerge() ? mergeChoice() : undefined });
  button.disabled = false;
  if (said[r.kind]) {
    const [line, short] = said[r.kind](r);
    status.textContent = line;
    toast(short);
    fill($('publish-warnings'), r.warnings.map((w) => h('div', { class: 'preview-warning' }, w)));
  } else if (r.kind === 'export_blocked') {
    status.textContent = blocked;
    fill($('publish-problems'), r.problems.map((p) => h('div', { class: 'impact-item problem' }, p)));
  } else if (r.kind === 'cancelled') {
    status.textContent = '';
  } else {
    status.textContent = r.message || failed;
  }
}

const EXPORT = { blocked: 'Export is blocked until these are fixed:', failed: 'The export did not finish.' };
const PRINT = { blocked: 'Printing is blocked until these are fixed:', failed: 'Nothing was printed.' };
const savedFiles = (r) => [savedFilesLine(r.file_names), `Exported ${r.file_names.length} files`];

const exportPdf = () =>
  make(
    $('btn-export'),
    'export_pdf',
    () => ({
      preset: $('select-pdf-preset').value,
      layers: $('chk-layers').checked,
      hidden_layers: hiddenLayers(),
      signback_marks: $('chk-signback-marks').checked,
      changes: shownChanges('chk-pdf-changes'),
    }),
    {
      exported: (r) => [`Saved ${r.file_name} (${r.pages} pages, PDF/A-2a and PDF/UA-1).`, `Exported ${r.file_name}`],
      exported_files: savedFiles,
    },
    EXPORT,
  );

const exportDocx = () =>
  make(
    $('btn-export-docx'),
    'export_docx',
    () => ({ changes: shownChanges('chk-docx-changes') }),
    {
      exported_docx: (r) => [`Saved ${r.file_name} (Word copy for editing).`, `Exported ${r.file_name}`],
      exported_files: savedFiles,
    },
    EXPORT,
  );

/** Prints what Publish would export as a PDF, from Windows' print dialog. */
const print = () =>
  make(
    $('btn-print'),
    'print',
    () => ({ signback_marks: $('chk-signback-marks').checked, changes: shownChanges('chk-pdf-changes') }),
    { printed: (r) => [printedLine(r.sheets, r.printer), `Sent to ${r.printer}`] },
    PRINT,
  );

/** Opens Publish to print the group `name`, or the open document. */
async function printFrom(name = THIS_DOCUMENT) {
  emit('show-workspace', 'publish');
  subtab('pdf');
  await listChoices(name);
  await print();
}

function subtab(name) {
  for (const t of ['pdf', 'signback']) {
    $(`subtab-${t}`).classList.toggle('active', t === name);
    show($(`publish-tab-${t}`), t === name);
  }
  if (name === 'signback') refreshReviews();
}

export function initPublish() {
  on('workspace', (name) => {
    if (name !== 'publish') return;
    show($('publish-changes'), hasChanges());
    renderProblems();
    listChoices().then(changeWhat);
  });
  on('state', () => {
    show($('publish-changes'), hasChanges());
    if (store.workspace === 'publish') renderProblems();
  });
  on('document-loaded', () => {
    // A mail merge is of the document it was chosen for.
    if (isGroup() && store.state?.documents > 1) return;
    $('select-export-what').value = THIS_DOCUMENT;
    syncWhat();
  });
  on('export-group', publish);
  on('mail-merge', () => publish(MAIL_MERGE));
  $('select-export-what').addEventListener('change', changeWhat);
  $('select-group-numbers').addEventListener('change', syncWhat);
  initMailMerge(renderPages);
  on('quick-export', exportPdf);
  $('btn-export').addEventListener('click', exportPdf);
  $('btn-export-docx').addEventListener('click', exportDocx);
  $('btn-print').addEventListener('click', print);
  on('print', printFrom);
  $('select-pdf-preset').addEventListener('change', syncPreset);
  $('chk-pdf-changes').addEventListener('change', renderPages);
  $('chk-layers').addEventListener('change', () => {
    syncLayerBoxes();
    renderPages();
  });
  for (const c of document.querySelectorAll('#publish-layers input[data-layer]')) {
    c.addEventListener('change', renderPages);
  }
  $('btn-publish-refresh').addEventListener('click', renderPages);
  $('subtab-pdf').addEventListener('click', () => subtab('pdf'));
  $('subtab-signback').addEventListener('click', () => subtab('signback'));
  $('btn-fix-first').addEventListener('click', () => emit('show-workspace', 'document'));
  initSignback();
}
