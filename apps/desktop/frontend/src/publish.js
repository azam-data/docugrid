// Publish workspace: preset, PDF layers, export checks, page preview, PDF
// and Word export, and printing.
import { call, callInOrder, settled } from './ipc.js';
import { $, h, fill, show, svgUrl, toast } from './dom.js';
import { store, on, emit } from './store.js';
import { initSignback } from './signback.js';
import { THIS_DOCUMENT, contentsNote, exportChoices, groupRequest, keptChoice, printedLine } from './exportmodel.js';

let urls = [];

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

const isGroup = () => $('select-export-what').value !== THIS_DOCUMENT;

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

// ---------------------------------------------------------------- a group

/** The group to export, or none for the open document. */
const groupChoice = () =>
  groupRequest({
    name: $('select-export-what').value,
    title: $('inp-group-title').value,
    runOn: $('select-group-numbers').value === 'run_on',
    cover: $('chk-group-cover').checked,
    contents: $('chk-group-contents').checked,
  });

function syncGroup() {
  show($('publish-group'), isGroup());
  show($('publish-changes'), hasChanges());
  $('inp-group-title').placeholder = $('select-export-what').value;
  $('group-contents-note').textContent = contentsNote($('select-group-numbers').value === 'run_on');
  $('publish-pages-of').textContent = isGroup() ? 'The open document’s. The group is laid out when you export it.' : '';
}

/** Fills the list of what there is to export; `pick` a group in it. */
async function listGroups(pick = $('select-export-what').value) {
  const several = store.state?.documents > 1;
  show($('publish-what'), several);
  const r = several ? await callInOrder('documents') : { groups: [] };
  const groups = r.groups ?? [];
  const chosen = keptChoice(groups, pick);
  fill(
    $('select-export-what'),
    exportChoices(groups).map(([value, label]) => h('option', { value }, label)),
  );
  $('select-export-what').value = chosen;
  syncGroup();
}

/** Opens the workspace to export the group `name`. */
async function publishGroup(name) {
  emit('show-workspace', 'publish');
  subtab('pdf');
  await listGroups(name);
  $('select-export-what').focus();
}

// ---------------------------------------------------------------- pages and files

async function renderPages() {
  const canvas = $('pdf-preview-canvas');
  fill(canvas, h('div', { class: 'muted' }, 'Drawing pages…'));
  await settled();
  const r = await call('preview', { max_pages: 6, hidden_layers: hiddenLayers(), changes: shownChanges('chk-pdf-changes') });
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

async function exportPdf() {
  const btn = $('btn-export');
  const status = $('export-status');
  btn.disabled = true;
  status.textContent = 'Checking the report…';
  await settled();
  const preset = $('select-pdf-preset').value;
  const layers = $('chk-layers').checked;
  const signback_marks = $('chk-signback-marks').checked;
  const r = await callInOrder('export_pdf', { preset, layers, hidden_layers: hiddenLayers(), signback_marks, changes: shownChanges('chk-pdf-changes'), group: groupChoice() });
  btn.disabled = false;
  if (r.kind === 'exported') {
    status.textContent = `Saved ${r.file_name} (${r.pages} pages, PDF/A-2a and PDF/UA-1).`;
    toast(`Exported ${r.file_name}`);
    if (r.warnings.length) fill($('publish-warnings'), r.warnings.map((w) => h('div', { class: 'preview-warning' }, w)));
  } else if (r.kind === 'export_blocked') {
    status.textContent = 'Export is blocked until these are fixed:';
    fill($('publish-problems'), r.problems.map((p) => h('div', { class: 'impact-item problem' }, p)));
  } else if (r.kind === 'cancelled') {
    status.textContent = '';
  } else {
    status.textContent = r.message || 'The export did not finish.';
  }
}

async function exportDocx() {
  const btn = $('btn-export-docx');
  const status = $('export-status');
  btn.disabled = true;
  status.textContent = 'Checking the report…';
  fill($('publish-warnings'));
  await settled();
  const r = await callInOrder('export_docx', { changes: shownChanges('chk-docx-changes'), group: groupChoice() });
  btn.disabled = false;
  if (r.kind === 'exported_docx') {
    status.textContent = `Saved ${r.file_name} (Word copy for editing).`;
    toast(`Exported ${r.file_name}`);
    if (r.warnings.length) fill($('publish-warnings'), r.warnings.map((w) => h('div', { class: 'preview-warning' }, w)));
  } else if (r.kind === 'export_blocked') {
    status.textContent = 'Export is blocked until these are fixed:';
    fill($('publish-problems'), r.problems.map((p) => h('div', { class: 'impact-item problem' }, p)));
  } else if (r.kind === 'cancelled') {
    status.textContent = '';
  } else {
    status.textContent = r.message || 'The export did not finish.';
  }
}

/** Prints what Publish would export as a PDF, from Windows' print dialog. */
async function print() {
  const btn = $('btn-print');
  const status = $('export-status');
  btn.disabled = true;
  status.textContent = 'Checking the report…';
  fill($('publish-warnings'));
  await settled();
  const signback_marks = $('chk-signback-marks').checked;
  const r = await callInOrder('print', { signback_marks, changes: shownChanges('chk-pdf-changes'), group: groupChoice() });
  btn.disabled = false;
  if (r.kind === 'printed') {
    status.textContent = printedLine(r.sheets, r.printer);
    toast(`Sent to ${r.printer}`);
    if (r.warnings.length) fill($('publish-warnings'), r.warnings.map((w) => h('div', { class: 'preview-warning' }, w)));
  } else if (r.kind === 'export_blocked') {
    status.textContent = 'Printing is blocked until these are fixed:';
    fill($('publish-problems'), r.problems.map((p) => h('div', { class: 'impact-item problem' }, p)));
  } else if (r.kind === 'cancelled') {
    status.textContent = '';
  } else {
    status.textContent = r.message || 'Nothing was printed.';
  }
}

/** Opens Publish to print the group `name`, or the open document. */
async function printFrom(name = THIS_DOCUMENT) {
  emit('show-workspace', 'publish');
  subtab('pdf');
  await listGroups(name);
  await print();
}

function subtab(name) {
  for (const t of ['pdf', 'signback']) {
    $(`subtab-${t}`).classList.toggle('active', t === name);
    show($(`publish-tab-${t}`), t === name);
  }
}

export function initPublish() {
  on('workspace', (name) => {
    if (name !== 'publish') return;
    show($('publish-changes'), hasChanges());
    listGroups();
    renderProblems();
    renderPages();
  });
  on('state', () => {
    show($('publish-changes'), hasChanges());
    if (store.workspace === 'publish') renderProblems();
  });
  on('document-loaded', () => {
    if (!(store.state?.documents > 1)) listGroups(THIS_DOCUMENT);
  });
  on('export-group', publishGroup);
  $('select-export-what').addEventListener('change', syncGroup);
  $('select-group-numbers').addEventListener('change', syncGroup);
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
