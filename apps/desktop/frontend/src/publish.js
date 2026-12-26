// Publish workspace: preset, PDF layers, export checks, page preview, PDF
// and Word export.
import { call, callInOrder, settled } from './ipc.js';
import { $, h, fill, show, svgUrl, toast } from './dom.js';
import { store, on, emit } from './store.js';
import { initSignback } from './signback.js';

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

/** The report has changes that wait to be accepted or rejected. */
const hasChanges = () => Boolean(store.state?.change_authors?.length);
const shownChanges = (box) => hasChanges() && $(box).checked;

/** The print shop's copy goes without sign-back marks. */
function syncPreset() {
  const shop = $('select-pdf-preset').value === 'print_shop';
  show($('print-shop-note'), shop);
  $('chk-signback-marks').disabled = shop;
}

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
  const r = await callInOrder('export_pdf', { preset, layers, hidden_layers: hiddenLayers(), signback_marks, changes: shownChanges('chk-pdf-changes') });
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
  const r = await callInOrder('export_docx', { changes: shownChanges('chk-docx-changes') });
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
    renderProblems();
    renderPages();
  });
  on('state', () => {
    show($('publish-changes'), hasChanges());
    if (store.workspace === 'publish') renderProblems();
  });
  on('quick-export', exportPdf);
  $('btn-export').addEventListener('click', exportPdf);
  $('btn-export-docx').addEventListener('click', exportDocx);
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
