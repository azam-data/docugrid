// Smart Sign-Back Review Studio (Publish ▸ Smart Sign-Back Studio).
// Three steps: load the PDF that was printed and line up scans of its signed pages,
// look at the ink and the warnings (and brush away specks), then save the
// signed PDF with its SHA-256 record. That PDF can be signed again, in a
// next round, with the same three steps. Rust does all the work; this page
// only shows pictures and numbers and never sees a folder path. It also
// keeps each review on this PC, to go on with later.
import { call } from './ipc.js';
import { $, h, fill, show, base64Url, toast } from './dom.js';
import { whenLabel } from './recentmodel.js';
import { isWeaker, linedUpText, allTicked, offers, ticksNeeded, atShare, clickSpot, readySpots, spotStep } from './signbackmodel.js';

const studio = {
  pdf: null, // { file_name, pages, size_bytes, sha256, round, signed_pages }
  scans: [], // from Rust, by page; a scan gets its pictures when first shown
  kept: false, // the review is written down on this PC
  selected: null, // scan id
  view: 'ink',
  finding: -1,
  busy: false,
  hand: null, // lining up the refused scan by hand: { pics, spots, refusal }
};
let urls = [];

/** The ticks before saving: what each is for, its row and its box. */
const TICKS = { findings: 'sb-accept', weaker: 'sb-weaker', signature: 'sb-signature' };
const ticked = () => Object.fromEntries(Object.entries(TICKS).map(([what, id]) => [what, $(id).checked]));
/** A tick is for what was there when it was set. */
const untick = () => Object.values(TICKS).forEach((id) => {
  $(id).checked = false;
});

function selectedScan() {
  return studio.scans.find((s) => s.scan === studio.selected) || null;
}

function pct(v, of) {
  return `${((v / of) * 100).toFixed(3)}%`;
}

function place(el, x, y, w, ht, scan) {
  el.style.left = pct(x, scan.page_width_mm);
  el.style.top = pct(y, scan.page_height_mm);
  el.style.width = pct(w, scan.page_width_mm);
  el.style.height = pct(ht, scan.page_height_mm);
  return el;
}

function kb(bytes) {
  return bytes >= 1024 * 1024 ? `${(bytes / 1024 / 1024).toFixed(2)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

function turnText(q) {
  return ['', ', turned a quarter right', ', upside down', ', turned a quarter left'][q] || '';
}

function setBusy(text) {
  studio.busy = Boolean(text);
  $('sb-busy').textContent = text || '';
  sync();
}

/** Enables what can be used now. */
function sync() {
  const s = selectedScan();
  const hasPdf = Boolean(studio.pdf);
  $('sb-open-pdf').disabled = studio.busy;
  $('sb-add-scan').disabled = !hasPdf || studio.busy;
  $('sb-page').disabled = !hasPdf || studio.busy;
  const canBrush = Boolean(s && s.has_ink) && studio.view === 'ink';
  $('sb-brush').disabled = !canBrush;
  if (!canBrush) $('sb-brush').checked = false;
  $('sb-brush-size').disabled = !canBrush;
  $('sb-undo').disabled = !s || !s.edits || studio.busy;
  const needed = ticksNeeded(studio.scans, studio.scans.length ? studio.pdf : null);
  for (const [what, id] of Object.entries(TICKS)) {
    show($(`${id}-row`), needed[what]);
    if (!needed[what]) $(id).checked = false;
  }
  const anyInk = studio.scans.some((x) => x.has_ink);
  $('sb-save').disabled = studio.busy || !anyInk || !allTicked(needed, ticked());
  $('sb-verify').disabled = studio.busy;
  for (const b of document.querySelectorAll('#sb-reviews button, #sb-next-round, #sb-offers button')) b.disabled = studio.busy;
  const sheet = document.querySelector('#sb-canvas .sb-sheet');
  if (sheet) sheet.classList.toggle('brushing', $('sb-brush').checked);
}

function scanBadges(s) {
  const out = [];
  const tamper = s.findings.filter((f) => f.kind !== 'ink_touches_print').length;
  const touch = s.findings.length - tamper;
  if (tamper) out.push(h('span', { class: 'sb-badge warn' }, `${tamper} warning${tamper === 1 ? '' : 's'}`));
  if (touch) out.push(h('span', { class: 'sb-badge look' }, `${touch} to look at`));
  if (!s.findings.length) out.push(h('span', { class: 'sb-badge ok' }, 'no warnings'));
  if (isWeaker(s)) out.push(h('span', { class: 'sb-badge look', title: 'Lined up by what is printed on the page, not by corner marks. Compare the ink with the paper.' }, 'weaker check'));
  if (!s.has_ink) out.push(h('span', { class: 'sb-badge look' }, 'no ink'));
  return out;
}

/** Says whether the scans will still be there after DocuGrid closes. */
function renderKept() {
  const text = studio.kept
    ? 'Kept on this PC: you can close DocuGrid and go on later.'
    : 'DocuGrid could not keep this review on this PC. Save the signed PDF before you close it.';
  fill($('sb-kept'), studio.scans.length ? text : '');
}

function renderScans() {
  renderKept();
  fill(
    $('sb-scans'),
    studio.scans.map((s) =>
      h(
        'div',
        {
          class: `sb-scan${s.scan === studio.selected ? ' selected' : ''}`,
          role: 'button',
          tabindex: '0',
          dataset: { scan: s.scan },
          onclick: () => select(s.scan),
          onkeydown: (e) => {
            if (e.key === 'Enter' || e.key === ' ') select(s.scan);
          },
        },
        h(
          'div',
          { class: 'sb-scan-main' },
          h('div', { class: 'sb-scan-name', title: s.file_name }, s.file_name),
          h(
            'div',
            { class: 'muted' },
            `Page ${s.page}${turnText(s.quarter_turns)} · ${Math.round(s.match_score * 100)} % match · ${linedUpText(s)}`,
          ),
          h('div', null, scanBadges(s)),
        ),
        h(
          'button',
          {
            class: 'btn-subtle btn-xs',
            type: 'button',
            'aria-label': `Remove ${s.file_name}`,
            onclick: (e) => {
              e.stopPropagation();
              removeScan(s.scan);
            },
          },
          '✕',
        ),
      ),
    ),
  );
}

function renderFindings() {
  const s = selectedScan();
  if (!s) {
    fill($('sb-findings'));
    return;
  }
  const items = s.findings.map((f, i) =>
    h(
      'div',
      {
        class: `sb-finding ${f.kind === 'ink_touches_print' ? 'touch' : 'tamper'}${i === studio.finding ? ' active' : ''}`,
        role: 'button',
        tabindex: '0',
        onclick: () => {
          studio.finding = studio.finding === i ? -1 : i;
          renderFindings();
          renderSheet();
        },
      },
      `${f.kind === 'ink_touches_print' ? 'Look at' : 'Warning'}: ${f.text} (${f.area_mm2.toFixed(1)} mm² at ${Math.round(f.x_mm)} mm from the left, ${Math.round(f.y_mm)} mm from the top)`,
    ),
  );
  fill(
    $('sb-findings'),
    items.length ? items : h('div', { class: 'ok-line' }, '✓ No changes to the printed content found on this page.'),
    s.notes.map((n) => h('div', { class: 'preview-warning' }, n)),
  );
}

function renderSheet() {
  const canvas = $('sb-canvas');
  for (const u of urls) URL.revokeObjectURL(u);
  urls = [];
  if (studio.hand) {
    renderHand(canvas);
    sync();
    return;
  }
  const s = selectedScan();
  if (!s) {
    fill(
      canvas,
      h(
        'div',
        { class: 'empty-state' },
        h('strong', null, studio.pdf ? 'No scan yet' : 'No PDF yet'),
        h('div', { class: 'muted' }, studio.pdf ? 'Add a scan or photo of a signed page.' : 'Open the PDF that was printed and add a scan or photo of a signed page.'),
      ),
    );
    sync();
    return;
  }
  if (!s.page_png) {
    fill(canvas, h('div', { class: 'empty-state muted' }, 'Opening the scan…'));
    sync();
    return;
  }
  const ink = studio.view === 'ink';
  const baseUrl = base64Url(ink ? s.page_png : s.aligned_png, 'image/png');
  urls.push(baseUrl);
  const sheet = h('div', { class: 'sb-sheet', id: 'sb-sheet', dataset: { scan: s.scan } });
  sheet.style.aspectRatio = `${s.page_width_mm} / ${s.page_height_mm}`;
  sheet.append(h('img', { class: 'sb-base', src: baseUrl, alt: ink ? `Page ${s.page} of the PDF with the ink` : `Page ${s.page} as scanned, straightened` }));
  if (ink && s.ink) {
    const inkUrl = base64Url(s.ink.png, 'image/png');
    urls.push(inkUrl);
    sheet.append(place(h('img', { class: 'sb-ink', src: inkUrl, alt: 'Ink from the scan' }), s.ink.x_mm, s.ink.y_mm, s.ink.w_mm, s.ink.h_mm, s));
    sheet.append(place(h('div', { class: 'sb-inkbox' }), s.ink.x_mm, s.ink.y_mm, s.ink.w_mm, s.ink.h_mm, s));
  }
  s.findings.forEach((f, i) => {
    const cls = `sb-box${f.kind === 'ink_touches_print' ? ' touch' : ''}${i === studio.finding ? ' active' : ''}`;
    sheet.append(place(h('div', { class: cls, title: f.text }), f.x_mm, f.y_mm, f.w_mm, f.h_mm, s));
  });
  attachBrush(sheet, s);
  const caption = ink
    ? `Page ${s.page} of ${studio.pdf ? studio.pdf.file_name : 'the PDF'}, with the ink that will be merged${s.edits ? ` (${s.edits} brush stroke${s.edits === 1 ? '' : 's'})` : ''}.`
    : `${s.file_name}, straightened onto page ${s.page}. Red boxes mark warnings; amber boxes are worth a look.`;
  fill(canvas, h('div', { class: 'sb-sheet-caption' }, caption), sheet);
  sync();
}

// ----- lining up by hand ---------------------------------------------------

/** One picture to click spots on, with the spots so far drawn on it. */
function spotPicture(side, url, alt, width, height, ratio) {
  const box = h('div', { class: 'sb-spot-pic', dataset: { side } });
  box.style.aspectRatio = ratio;
  box.append(h('img', { src: url, alt, draggable: 'false' }));
  const keyX = side === 'page' ? 'page_x_mm' : 'scan_x';
  const keyY = side === 'page' ? 'page_y_mm' : 'scan_y';
  studio.hand.spots.forEach((spot, i) => {
    if (spot[keyX] === undefined) return;
    const dot = h('span', { class: 'sb-spot' }, String(i + 1));
    dot.style.left = pct(spot[keyX], width);
    dot.style.top = pct(spot[keyY], height);
    box.append(dot);
  });
  box.addEventListener('click', (e) => {
    if (studio.busy) return;
    const r = box.getBoundingClientRect();
    const [x, y] = atShare((e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height, width, height);
    studio.hand.spots = clickSpot(studio.hand.spots, side, x, y);
    renderSheet();
  });
  return box;
}

function renderHand(canvas) {
  const { pics, spots } = studio.hand;
  const pageUrl = base64Url(pics.page_png, 'image/png');
  const scanUrl = base64Url(pics.scan_png, 'image/png');
  urls.push(pageUrl, scanUrl);
  const ready = readySpots(spots);
  fill(
    canvas,
    h(
      'div',
      { class: 'sb-hand' },
      h('div', { class: 'sb-sheet-caption' }, `Line up ${pics.file_name} with page ${pics.page} by hand. ${spotStep(spots)}`),
      h(
        'div',
        { class: 'sb-hand-row' },
        h('figure', null, h('figcaption', { class: 'muted' }, `Page ${pics.page} of the PDF`), spotPicture('page', pageUrl, `Page ${pics.page} of the PDF`, pics.page_width_mm, pics.page_height_mm, `${pics.page_width_mm} / ${pics.page_height_mm}`)),
        h('figure', null, h('figcaption', { class: 'muted' }, 'The scan'), spotPicture('scan', scanUrl, pics.file_name, pics.scan_width_px, pics.scan_height_px, `${pics.scan_width_px} / ${pics.scan_height_px}`)),
      ),
      h(
        'div',
        { class: 'sb-hand-actions' },
        h('button', { id: 'sb-hand-go', class: 'btn-primary', type: 'button', disabled: !ready || studio.busy, onclick: () => addScan({ page: pics.page, again: true, spots: ready }) }, 'Line up with these spots'),
        h('button', { class: 'btn-subtle', type: 'button', disabled: !spots.length || studio.busy, onclick: () => { studio.hand.spots = []; renderSheet(); } }, 'Clear spots'),
        h('button', { class: 'btn-subtle', type: 'button', disabled: studio.busy, onclick: () => stopHand() }, 'Cancel'),
      ),
      h('div', { class: 'muted' }, 'DocuGrid still checks the print against your spots, and the check stays a weaker one: compare the ink with the paper before saving.'),
    ),
  );
}

/** Opens the refused scan beside its page, to match spots on both. */
async function startHand(refusal) {
  const page = Number($('sb-page').value) || (studio.pdf && studio.pdf.pages === 1 ? 1 : null);
  if (!page) {
    toast('Pick the page of the scan under “Page of the scan” first, then click “Line it up by hand” again.', 'error');
    $('sb-page').focus();
    return;
  }
  setBusy('Opening the scan…');
  const r = await call('signback_refused_scan', { page });
  setBusy('');
  if (r.kind !== 'signback_refused') {
    toast(r.message || 'The scan could not be opened.', 'error');
    return;
  }
  studio.hand = { pics: r, spots: [], refusal };
  renderSheet();
}

function stopHand() {
  studio.hand = null;
  renderSheet();
}

// ----- brush ------------------------------------------------------------

function attachBrush(sheet, s) {
  let points = null;
  let svg = null;
  const toMm = (e) => {
    const r = sheet.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * s.page_width_mm, ((e.clientY - r.top) / r.height) * s.page_height_mm];
  };
  const radius = () => Number($('sb-brush-size').value) || 1.5;
  const dot = (p) => {
    const c = document.createElementNS('http://www.w3.org/2000/svg', 'circle');
    c.setAttribute('cx', String(p[0]));
    c.setAttribute('cy', String(p[1]));
    c.setAttribute('r', String(radius()));
    svg.append(c);
  };
  sheet.addEventListener('pointerdown', (e) => {
    if (!$('sb-brush').checked || studio.busy || e.button !== 0) return;
    e.preventDefault();
    sheet.setPointerCapture(e.pointerId);
    svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('class', 'sb-stroke');
    svg.setAttribute('viewBox', `0 0 ${s.page_width_mm} ${s.page_height_mm}`);
    svg.setAttribute('preserveAspectRatio', 'none');
    sheet.append(svg);
    points = [toMm(e)];
    dot(points[0]);
  });
  sheet.addEventListener('pointermove', (e) => {
    if (!points) return;
    const p = toMm(e);
    const q = points[points.length - 1];
    if (Math.hypot(p[0] - q[0], p[1] - q[1]) < radius() / 3) return;
    if (points.length < 5000) {
      points.push(p);
      dot(p);
    }
  });
  const end = async () => {
    if (!points) return;
    const stroke = { points, radius_mm: radius() };
    points = null;
    const r = await call('signback_erase', { scan: s.scan, strokes: [stroke] });
    applyInk(r);
  };
  sheet.addEventListener('pointerup', end);
  sheet.addEventListener('pointercancel', end);
}

function applyInk(r) {
  if (r.kind !== 'signback_ink') {
    toast(r.message || 'The ink could not be changed.', 'error');
    renderSheet();
    return;
  }
  const s = studio.scans.find((x) => x.scan === r.scan);
  if (!s) return;
  s.ink = r.ink;
  s.has_ink = Boolean(r.ink);
  s.edits = r.edits;
  studio.kept = r.kept;
  renderScans();
  renderSheet();
}

// ----- actions ------------------------------------------------------------

async function select(id) {
  studio.hand = null;
  studio.selected = id;
  studio.finding = -1;
  renderScans();
  renderFindings();
  renderSheet();
  const s = selectedScan();
  if (!s || s.page_png) return;
  const r = await call('signback_show_scan', { scan: id });
  if (r.kind !== 'signback_scan') {
    toast(r.message || 'The scan could not be shown.', 'error');
    return;
  }
  Object.assign(s, r);
  if (studio.selected === id) renderSheet();
}

/** Which sign-back round this is, and what is signed already. */
function roundText({ round, signed_pages: pages }) {
  const which = pages.length === 1 ? `page ${pages[0]}` : `pages ${pages.join(', ')}`;
  return `Round ${round}: ${which} signed before. Add the scans of what was signed since.`;
}

/** Opens a PDF, picked now or one of a kept review, with what is kept of it. */
async function openPdf(cmd, args) {
  setBusy('Opening the PDF…');
  const r = await call(cmd, args);
  setBusy('');
  if (r.kind === 'cancelled') return;
  if (r.kind !== 'signback_pdf') {
    // The studio still has the PDF from before.
    toast(r.message || 'The PDF could not be opened.', 'error');
    $('sb-busy').textContent = r.message || 'The PDF could not be opened.';
    return;
  }
  studio.pdf = r;
  studio.scans = r.scans;
  studio.kept = r.kept;
  studio.hand = null;
  offer(null);
  const saved = 'A signed PDF of these scans has been saved. Open it above to add the signatures of a next round.';
  fill($('sb-result'), r.saved ? h('div', { class: 'muted' }, saved) : null);
  fill(
    $('sb-pdf'),
    h('div', { class: 'sb-scan-name' }, r.file_name),
    h('div', null, `${r.pages} page${r.pages === 1 ? '' : 's'} · ${kb(r.size_bytes)} · SHA-256 ${r.sha256.slice(0, 12)}…`),
    r.round > 1 ? h('div', { id: 'sb-round' }, roundText(r)) : null,
    r.warning ? h('div', { class: 'preview-warning', id: 'sb-pdf-warning' }, r.warning) : null,
  );
  const pages = [h('option', { value: '' }, 'Find the page for me')];
  for (let i = 1; i <= r.pages; i += 1) pages.push(h('option', { value: String(i) }, `Page ${i}`));
  fill($('sb-page'), pages);
  untick();
  if (r.scans.length) toast(`Your review is back, with ${scanCount(r.scans.length)}.`);
  if (r.lost) {
    const them = r.lost === 1 ? '1 scan could not be brought back. Add it again.' : `${r.lost} scans could not be brought back. Add them again.`;
    $('sb-busy').textContent = them;
  }
  select(r.scans.length ? r.scans[0].scan : null);
  refreshReviews();
}

const scanCount = (n) => `${n} scan${n === 1 ? '' : 's'}`;

function reviewRow(review) {
  const what = [scanCount(review.scans), whenLabel(review.at, Date.now()), review.saved ? 'signed PDF saved' : ''].filter(Boolean).join(', ');
  return h(
    'div',
    { class: 'recovery-row' },
    h('div', { class: 'recovery-name' }, h('strong', { dir: 'auto', title: review.file_name }, review.file_name), h('div', { class: 'muted' }, what)),
    h('button', { class: 'btn-subtle btn-xs', type: 'button', onclick: () => openPdf('signback_open_review', { id: review.id }) }, 'Go on'),
    h(
      'button',
      {
        class: 'btn-subtle btn-xs',
        type: 'button',
        onclick: async (e) => {
          // A second press: a review can't be brought back.
          const button = e.currentTarget;
          if (!button.dataset.sure) {
            button.dataset.sure = '1';
            button.textContent = 'Delete for good?';
            return;
          }
          const r = await call('signback_drop_review', { id: review.id });
          if (r.kind === 'error') toast(r.message, 'error');
          else drawReviews(r.reviews);
        },
      },
      'Delete',
    ),
  );
}

/** The reviews kept from before, but for the open one. */
function drawReviews(reviews) {
  const others = reviews.filter((r) => r.id !== studio.pdf?.sha256);
  fill($('sb-reviews'), others.length ? [h('span', { class: 'panel-label' }, 'Reviews kept on this PC'), others.map(reviewRow)] : null);
}

/** Lists the kept reviews, when the studio is shown or another PDF is in it. */
export async function refreshReviews() {
  const r = await call('signback_reviews');
  if (r.kind === 'signback_reviews') drawReviews(r.reviews);
}

/** Offers what may still work for a scan that was refused; none clears it. */
function offer(refusal) {
  const list = refusal ? offers(refusal, Number($('sb-page').value) || null) : [];
  fill(
    $('sb-offers'),
    list.length && refusal.alike_pages ? h('span', { class: 'panel-label' }, 'Which page is it?') : null,
    list.map(({ text, args, hand }) => h('button', { class: 'btn-subtle btn-xs', type: 'button', onclick: () => (hand ? startHand(refusal) : addScan(args)) }, text)),
  );
}

/** Adds a scan: one to pick now, or the one refused last, another way. */
async function addScan(another) {
  const pageValue = $('sb-page').value;
  const args = another || (pageValue ? { page: Number(pageValue) } : {});
  setBusy('Lining up the scan and looking for ink…');
  const r = await call('signback_add_scan', args);
  setBusy('');
  if (r.kind === 'cancelled') return;
  if (r.kind !== 'signback_scan') {
    toast(r.message || 'The scan could not be checked.', 'error');
    $('sb-busy').textContent = r.message || 'The scan could not be checked.';
    offer(r);
    if (studio.hand && !r.by_hand) stopHand();
    return;
  }
  offer(null);
  studio.hand = null;
  untick();
  studio.scans.push(r);
  studio.scans.sort((a, b) => a.page - b.page);
  studio.kept = r.kept;
  fill($('sb-result'));
  select(r.scan);
}

async function removeScan(id) {
  const r = await call('signback_remove_scan', { scan: id });
  if (r.kind !== 'ok') {
    toast(r.message || 'The scan could not be removed.', 'error');
    return;
  }
  studio.scans = studio.scans.filter((s) => s.scan !== id);
  select(studio.selected === id ? (studio.scans[0]?.scan ?? null) : studio.selected);
}

async function undoStroke() {
  const s = selectedScan();
  if (!s) return;
  applyInk(await call('signback_undo_erase', { scan: s.scan }));
}

function recordText(rec) {
  const lines = [
    `Original PDF SHA-256: ${rec.original_sha256}`,
    `Original length: ${rec.original_length} bytes`,
    `Signed PDF SHA-256: ${rec.signed_sha256}`,
    `Tool: ${rec.tool}`,
  ];
  for (const p of rec.pages) {
    lines.push(
      `${rec.rounds > 1 ? `Round ${p.round}, page` : 'Page'} ${p.page}: scan ${p.scan_sha256}`,
      `  ink ${p.ink_sha256}`,
      `  match ${Math.round(p.match_score * 100)} %, ${p.findings} finding${p.findings === 1 ? '' : 's'}, ${isWeaker(p) ? 'lined up by its print (a weaker check), ' : ''}${p.ink_edits} brush stroke${p.ink_edits === 1 ? '' : 's'}`,
    );
  }
  return lines.join('\n');
}

function recordChecks(rec) {
  const again = rec.updates_after_original - rec.rounds;
  const line = (ok, yes, no) => h('div', { class: ok ? 'ok-line' : 'preview-warning' }, ok ? `✓ ${yes}` : no);
  return [
    line(rec.original_intact, 'The original PDF is intact, byte for byte.', 'The original PDF has changed.'),
    line(rec.original_readable, 'The original PDF still opens on its own.', 'The original PDF no longer opens on its own.'),
    line(
      again === 0,
      'Nothing was saved over the signed copy.',
      `The file was saved ${again} more time(s) after signing.`,
    ),
    line(rec.overlay_locked, 'The ink is on locked layers.', 'The ink is not on a locked layer.'),
    rec.rounds > 1 ? h('div', { class: 'muted' }, `Signed back in ${rec.rounds} rounds.`) : null,
  ];
}

async function save() {
  setBusy('Merging the ink and checking the signed PDF…');
  const r = await call('signback_save', {
    accept_findings: $('sb-accept').checked,
    accept_weaker_check: $('sb-weaker').checked,
    accept_signature_break: $('sb-signature').checked,
  });
  setBusy('');
  if (r.kind === 'cancelled') return;
  if (r.kind !== 'signback_saved') {
    fill($('sb-result'), h('div', { class: 'preview-warning' }, r.message || 'The signed PDF was not saved.'));
    return;
  }
  toast(`Saved ${r.file_name}`);
  const added = r.signed_bytes - r.original_bytes;
  fill(
    $('sb-result'),
    h('div', { class: 'export-status', role: 'status' }, `Saved ${r.file_name}.`),
    h('div', null, `Size: ${kb(r.original_bytes)} before → ${kb(r.signed_bytes)} signed (+${kb(added)}).`),
    recordChecks(r.record),
    h(
      'button',
      {
        id: 'sb-next-round',
        class: 'btn-subtle',
        type: 'button',
        title: 'Open the signed PDF here, to add what others sign on it later',
        onclick: () => openPdf('signback_next_round'),
      },
      'Start the next round',
    ),
    h('span', { class: 'panel-label' }, 'SHA-256 audit record'),
    h('div', { class: 'sb-record', id: 'sb-record' }, recordText(r.record)),
  );
}

async function verify() {
  setBusy('Checking the signed PDF…');
  const r = await call('signback_verify');
  setBusy('');
  if (r.kind === 'cancelled') return;
  if (r.kind !== 'signback_verified') {
    fill($('sb-result'), h('div', { class: 'preview-warning' }, r.message || 'The PDF could not be checked.'));
    return;
  }
  fill(
    $('sb-result'),
    h('div', { class: 'export-status', role: 'status' }, `${r.file_name}: ${r.record.ok ? 'the sign-back record checks out.' : 'the sign-back record does NOT check out.'}`),
    recordChecks(r.record),
    h('span', { class: 'panel-label' }, 'SHA-256 audit record'),
    h('div', { class: 'sb-record', id: 'sb-record' }, recordText(r.record)),
  );
}

export function initSignback() {
  $('sb-open-pdf').addEventListener('click', () => openPdf('signback_open_pdf'));
  $('sb-add-scan').addEventListener('click', () => addScan());
  $('sb-undo').addEventListener('click', undoStroke);
  $('sb-save').addEventListener('click', save);
  $('sb-verify').addEventListener('click', verify);
  for (const id of Object.values(TICKS)) $(id).addEventListener('change', sync);
  $('sb-brush').addEventListener('change', sync);
  for (const r of document.querySelectorAll('input[name="sb-view"]')) {
    r.addEventListener('change', () => {
      studio.view = r.value;
      renderSheet();
    });
  }
  sync();
}
