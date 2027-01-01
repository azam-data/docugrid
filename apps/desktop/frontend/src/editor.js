// Document workspace: the block editor (ProseMirror) kept in step with the
// Rust document through AST commands, plus the three formatting layers:
// A) the format strip, B) the selection bubble menu, C) the empty-line "+".
import { Fragment, Slice } from 'prosemirror-model';
import { EditorState, Plugin, PluginKey, TextSelection, NodeSelection } from 'prosemirror-state';
import { EditorView, Decoration, DecorationSet } from 'prosemirror-view';
import { keymap } from 'prosemirror-keymap';
import { baseKeymap, chainCommands, exitCode, splitBlockAs, deleteSelection } from 'prosemirror-commands';
import { inputRules, InputRule } from 'prosemirror-inputrules';
import { cleanLook } from './listlook.js';
import { atItemStart, changeList, itemMarkers, moveItemBy } from './listmodel.js';
import { schema, isSafeLink, keptAttrs, listOf, trackAttrs, COLOR_RE } from './schema.js';
import { blockToNode, docToNode, snapshot, diff, collectPills, lookOfMarks, newBlockId, newSectionId, nodeToBlock, nodesToInlines } from './ast.js';
import { boxKind, insertAsk } from './insertmodel.js';
import { applyLook, spansIn } from './celllook.js';
import { isDeleted, isGone, liveText, passGone, tracked, untracked, withoutDeleted } from './trackmodel.js';
import { trackingBy } from './tracking.js';
import { atFrameEdge, canvasPlugin } from './canvasdoc.js';
import { addSidebar, atSidebarEdge, belowSidebar, leaveSidebar, removeSidebar, setSidebar, sidebarAt, sidebarPlugin } from './sidebardoc.js';
import { DIVIDER } from './paragraphmodel.js';
import { planMove, runEnd, shortText } from './outlinemodel.js';
import { call, callInOrder } from './ipc.js';
import { h, $, fill, show, svgUrl, base64Url, toast, placeNear, hideOnOutsideClick } from './dom.js';
import { openEquationBox } from './equationbox.js';
import { pickPicture } from './pictures.js';
import { store, emit, on, absorb, setState } from './store.js';
import { colorPanel } from './colorpicker.js';
import { columnList } from './columnlist.js';
import { openSparkline, sparklineView } from './sparklines.js';
import { paragraphStyle, shownAlign, shownMarks } from './ownstylesmodel.js';
import { indexView, openIndexTerm } from './indexing.js';
import { crossRefTargets } from './notesmodel.js';
import { contentsView, crossRefView, noteView, openContents, openCrossRef, openNote } from './notes.js';
import { bibliographyView, citationView, openBibliography, openCitation } from './citations.js';
import { sectionView, repaintSheets, setPageMap, currentPageMap, pageGap, schedulePageLayout } from './sheets.js';
import { sectionBreaks } from './pagelook.js';
import { figureAfter, firstLetterLength, PLACES } from './pagemath.js';
import { markLabel } from './steplabel.js';
import { aligned, askedBlocks, blockSet, isAsked, kindSet, listToggled, switchMark, textPlace, wordsCleared, wordsMarked } from './restyle.js';

let view = null;
let synced = []; // snapshot of what Rust holds
let placeholderIds = new Set();
let generation = 0;
let sealTimer = 0;
let lastBlockId = null;
let pillTimer = 0;
const pillEls = new Set(); // { ref, el }
const blobUrls = new Map(); // key -> object URL (charts, images)

// ---------------------------------------------------------------- sync

function blockIdAt(state) {
  const $from = state.selection.$from;
  return $from.depth >= 2 ? $from.node(2).attrs.id : null;
}

const idKey = new PluginKey('ids');
const idPlugin = new Plugin({
  key: idKey,
  appendTransaction(trs, _old, state) {
    if (!trs.some((t) => t.docChanged)) return null;
    const seen = new Set();
    let tr = null;
    state.doc.forEach((sec, secOffset) => {
      let sid = sec.attrs.id;
      if (!sid || seen.has(sid)) {
        sid = newSectionId();
        tr = tr || state.tr;
        tr.setNodeMarkup(secOffset, null, { ...sec.attrs, id: sid });
      }
      seen.add(sid);
      sec.forEach((block, blockOffset) => {
        const id = block.attrs.id;
        if (!id || seen.has(id)) {
          tr = tr || state.tr;
          tr.setNodeMarkup(secOffset + 1 + blockOffset, null, { ...block.attrs, id: newBlockId() });
          seen.add(tr.doc.nodeAt(secOffset + 1 + blockOffset).attrs.id);
        } else {
          seen.add(id);
        }
      });
    });
    return tr;
  },
});

/** Sends what changed since `synced` to Rust as one edit; `more` commands on
 * what this editor doesn't hold (comments) are in the same undo step. Edits one after
 * another with the same `coalesce` are one step together. `ask` is the core's
 * named command for the edit (`restyle.js`), sent in its place. */
function sendChanges(state, label, { more = [], coalesce = null, ask = null } = {}) {
  const after = snapshot(state.doc);
  // Placeholders (an empty section's first line) exist only in the editor
  // until something is typed into them.
  const live = after.map((s) => ({ ...s, blocks: s.blocks.filter((b) => !isUntouchedPlaceholder(b)) }));
  const cmds = diff(synced, live);
  const known = ask && new Set(synced.flatMap((s) => s.blocks.map((b) => b.id)));
  synced = live;
  cmds.push(...more);
  if (!cmds.length) return;
  // Not for a block that the core doesn't have yet (an untouched line).
  if (ask && isAsked(ask, cmds) && [...askedBlocks({ ...ask, ids: [] }), ...(ask.after ? [ask.after] : [])].every((id) => known.has(id))) {
    sendAsked(ask);
    return;
  }
  const typing = cmds.length === 1 && cmds[0].op === 'replace_block';
  const gen = generation;
  callInOrder('edit', {
    label: label || (typing ? 'Typing' : 'Edit'),
    commands: cmds,
    coalesce: typing && !label ? `typing:${cmds[0].block.id}` : coalesce,
  }).then((resp) => {
    if (gen === generation) accepted(resp);
  });
  sealSoon();
}

/** Takes in the core's answer to an edit; false when it was refused, and the
 * document is read again. */
function accepted(resp) {
  if (resp.kind === 'error') {
    toast(`That change was not accepted: ${resp.message}`, 'error');
    reloadDocument();
    return false;
  }
  absorb(resp);
  emit('document-changed');
  schedulePills();
  return true;
}

/** Sends the named command `ask`, which this editor has shown already. */
function sendAsked({ cmd, ...args }) {
  const gen = generation;
  const shown = new Map(synced.flatMap((s) => s.blocks.map((b) => [b.id, b.node])));
  callInOrder(cmd, args).then((resp) => {
    if (gen !== generation) return;
    if (resp.kind === 'text_changed') takeBlocks(resp.blocks, shown);
    accepted(resp);
  });
}

/** Puts the core's `blocks` in where they are not as this editor has `shown`
 * them: what the core made of them is what counts. One that was edited since
 * was sent to the core again as it is here. */
function takeBlocks(blocks, shown) {
  const { tr, selection } = view.state;
  for (const block of blocks) {
    const pos = blockPosById(block.id);
    const node = pos < 0 ? null : tr.doc.nodeAt(tr.mapping.map(pos));
    const made = node && blockToNode(block);
    if (node && node === shown.get(block.id) && !node.eq(made)) tr.replaceWith(tr.mapping.map(pos), tr.mapping.map(pos) + node.nodeSize, made);
  }
  if (!tr.docChanged) return;
  const at = (pos) => tr.doc.resolve(Math.min(pos, tr.doc.content.size));
  if (selection instanceof TextSelection) tr.setSelection(TextSelection.between(at(selection.anchor), at(selection.head)));
  view.dispatch(tr.setMeta('remote', true));
  const made = new Map(snapshot(view.state.doc).flatMap((s) => s.blocks.map((b) => [b.id, b.node])));
  const taken = new Set(blocks.map((b) => b.id));
  synced = synced.map((s) => ({ ...s, blocks: s.blocks.map((b) => (taken.has(b.id) && b.node === shown.get(b.id) ? { ...b, node: made.get(b.id) ?? b.node } : b)) }));
}

/** Ends the typing step after a pause. */
function sealSoon() {
  window.clearTimeout(sealTimer);
  sealTimer = window.setTimeout(() => callInOrder('seal_step'), 1500);
}

function isUntouchedPlaceholder(b) {
  if (!placeholderIds.has(b.id)) return false;
  if (b.node.type.name === 'paragraph' && b.node.content.size === 0) return true;
  placeholderIds.delete(b.id);
  return false;
}

/** The empty line that a section can't be without in this editor, for one
 * with no blocks of its own: a free-layout page with nothing on it. */
export const emptyLines = {
  make() {
    const id = newBlockId();
    placeholderIds.add(id);
    return schema.nodes.paragraph.create({ id });
  },
  is: (node) => isUntouchedPlaceholder({ id: node.attrs.id, node }),
};

/** Puts the new document `astDoc` in the editor. `keepSelection`: false
 * (start), true (about where it was), 'change' (at the end of what
 * changed, for undo and redo on the pages), or an editor position. */
export function setDocument(astDoc, keepSelection = false) {
  generation += 1;
  typedAt = null;
  const pmDoc = docToNode(astDoc);
  // Give placeholders ids now; they are not in Rust yet.
  placeholderIds = new Set();
  let tr = EditorState.create({ doc: pmDoc }).tr;
  pmDoc.forEach((sec, off) => {
    sec.forEach((b, bOff) => {
      if (!b.attrs.id) {
        const id = newBlockId();
        placeholderIds.add(id);
        tr.setNodeMarkup(off + 1 + bOff, null, { ...b.attrs, id });
      }
    });
  });
  const doc = tr.doc;
  let selection;
  if (view && keepSelection) {
    let pos = view.state.selection.from;
    if (keepSelection === 'change') pos = changeEnd(view.state.doc, doc) ?? pos;
    else if (keepSelection !== true) pos = keepSelection;
    pos = Math.min(pos, doc.content.size - 1);
    selection = TextSelection.near(doc.resolve(Math.max(1, pos)));
  }
  const state = EditorState.create({ doc, selection, plugins: view ? view.state.plugins : plugins() });
  synced = snapshot(doc).map((s) => ({ ...s, blocks: s.blocks.filter((b) => !placeholderIds.has(b.id)) }));
  if (view) view.updateState(state);
  else view = mount(state);
  $('paper-title').value = astDoc.title;
  renderOutline();
  schedulePills(0);
  emit('document-changed');
}

export async function reloadDocument() {
  const resp = await call('document');
  if (resp.kind === 'document') {
    setState(resp.state);
    setDocument(resp.document, true);
  }
}

/** Where the change from `before` to `after` ends in `after` (null when
 * nothing changed). */
function changeEnd(before, after) {
  const start = before.content.findDiffStart(after.content);
  if (start === null) return null;
  const end = before.content.findDiffEnd(after.content);
  return end ? Math.max(start, end.b) : start;
}

/** Undoes the last change to the file, whatever it changed; `atChange` puts
 * the cursor where the text was undone (on the pages), else it stays about
 * where it was. Answers 'text', or 'aside' when the open document's text
 * stayed as it was; false when nothing was undone. */
export async function undo(atChange = false) {
  return undoOrRedo('undo', atChange);
}

export async function redo(atChange = false) {
  return undoOrRedo('redo', atChange);
}

/** What to tell the panels when undo changed a part of the file. */
const PART_EVENTS = {
  calc: ['calc-changed', 'document'],
  data: ['data-changed'],
  look: ['theme-changed'],
  documents: ['documents-changed'],
};

async function undoOrRedo(kind, atChange) {
  // Undoing a correction just made: typing goes on where it was.
  const corrected = kind === 'undo' && lastCorrection?.after === view.state.doc ? lastCorrection.caret : null;
  const open = store.state?.document;
  const resp = await callInOrder(kind);
  if (resp.kind === 'error') toast(resp.message, 'error');
  if (resp.kind !== 'document') return false;
  const step = resp.undone;
  if (!step) {
    // Nothing to undo: the window still shows the report as the core has it.
    setState(resp.state);
    setDocument(resp.document, true);
    return false;
  }
  const inText = step.changed.includes('text');
  if (resp.state.document !== open) {
    // The step added the open document, or took it away.
    emit('undo-opened', resp);
  } else {
    setState(resp.state);
    if (inText) setDocument(resp.document, corrected ?? (atChange ? 'change' : true));
  }
  for (const part of step.changed) if (PART_EVENTS[part]) emit(...PART_EVENTS[part]);
  // Nothing in the text shows it: say what it was.
  if (!inText) toast(`${kind === 'undo' ? 'Undone' : 'Redone'}: ${step.label}`);
  return inText ? 'text' : 'aside';
}

// ---------------------------------------------------------------- pills

function schedulePills(delay = 400) {
  window.clearTimeout(pillTimer);
  pillTimer = window.setTimeout(refreshPills, delay);
}

export async function refreshPills() {
  if (!view) return;
  const refs = collectPills(view.state.doc);
  if (!refs.length) return;
  const resp = await call('resolve_pills', { references: refs });
  if (resp.kind !== 'pills') return;
  refs.forEach((r, i) => store.pills.set(r, resp.values[i]));
  for (const p of pillEls) paintPill(p);
}

// A pill is painted as soon as its node view is made (before ProseMirror puts
// it in the page) and again whenever values change; destroy() forgets it.
function paintPill(p) {
  const v = store.pills.get(p.ref);
  p.el.textContent = v === undefined ? '…' : v === null ? '#REF!' : v;
  p.el.classList.toggle('broken', v === null);
}

on('charts-changed', () => refreshAllCharts());

on('calc-changed', () => {
  schedulePills(0);
  refreshAllCharts();
  // Table views show the cells and their formats as Calc has them now.
  for (const body of document.querySelectorAll('.embed-body[data-table]')) renderTablePreview(body.dataset.table, body);
});

// ---------------------------------------------------------------- node views

function stopInside(dom) {
  return (e) => {
    const t = e.target;
    return dom.contains(t) && ['INPUT', 'SELECT', 'TEXTAREA', 'BUTTON'].includes(t.tagName);
  };
}

function captionText(caption) {
  return (caption || []).map((i) => (i.type === 'text' ? i.text : '')).join('');
}

function captionInput(node, getPos, label) {
  const input = h('input', { class: 'caption-input', type: 'text', placeholder: label, value: captionText(node.attrs.caption), 'aria-label': label });
  input.addEventListener('change', () => {
    const pos = getPos();
    const current = view.state.doc.nodeAt(pos);
    const text = input.value.trim();
    view.dispatch(view.state.tr.setNodeMarkup(pos, null, { ...current.attrs, caption: text ? [{ type: 'text', text }] : [] }));
  });
  return input;
}

function setAttr(getPos, attrs) {
  const pos = getPos();
  const current = view.state.doc.nodeAt(pos);
  view.dispatch(view.state.tr.setNodeMarkup(pos, null, { ...current.attrs, ...attrs }));
}

function blobFor(key, make) {
  if (blobUrls.has(key)) return Promise.resolve(blobUrls.get(key));
  return make().then((url) => {
    if (url) blobUrls.set(key, url);
    return url;
  });
}

/** Redraws every picture of a chart after it was edited or its data changed. */
export async function refreshChart(id) {
  const old = blobUrls.get(`chart:${id}`);
  blobUrls.delete(`chart:${id}`);
  const r = await call('chart_svg', { id });
  if (r.kind !== 'chart') return;
  const url = svgUrl(r.svg);
  blobUrls.set(`chart:${id}`, url);
  for (const img of document.querySelectorAll('img.chart-img')) {
    if (img.dataset.chart === id) img.src = url;
  }
  if (old) URL.revokeObjectURL(old);
}

/** Live charts follow their Calc table. */
function refreshAllCharts() {
  for (const key of [...blobUrls.keys()]) {
    if (key.startsWith('chart:')) refreshChart(key.slice(6));
  }
}

/** How a table sits on the page, and the lines it has of itself (the
 * borders set in Calc come over them): [value, name]. */
export const TABLE_LAYOUTS = [
  ['fit_margin', 'Fit to margins'],
  ['auto_landscape', 'Landscape when wide'],
  ['repeat_header', 'Repeat header on each page'],
];
export const TABLE_LINES = [
  ['all', 'Lines round every cell'],
  ['rows', 'Lines between rows'],
  ['header', 'Lines at the header and end'],
  ['none', 'No lines but your borders'],
];

const nodeViews = {
  section: (node) => sectionView(node),
  data_pill(node) {
    const el = h('span', { class: 'data-pill', title: node.attrs.reference, 'data-ref': node.attrs.reference });
    const p = { ref: node.attrs.reference, el };
    pillEls.add(p);
    paintPill(p);
    el.addEventListener('mousedown', (e) => {
      e.preventDefault();
      showPillTooltip(el, node.attrs.reference);
    });
    return { dom: el, destroy: () => pillEls.delete(p) };
  },
  sparkline: (node, v, getPos) => sparklineView(node.attrs, () => editSparkline(getPos())),
  citation: (node, v, getPos) => citationView(node.attrs, () => editCitation(getPos())),
  index: (node) => indexView(node),
  bibliography: (node, v, getPos) => bibliographyView(node, () => editAtom(getPos(), openBibliography, 'Change reference list')),
  math_inline(node, v, getPos) {
    const el = h('span', { class: 'math-inline', title: 'Equation (click to edit)' }, node.attrs.latex);
    el.addEventListener('mousedown', (e) => {
      e.preventDefault();
      openMath(el.getBoundingClientRect(), { inline: true, latex: node.attrs.latex, pos: getPos() });
    });
    return { dom: el };
  },
  cross_ref: (node, v, getPos) => crossRefView(node, reportBlocks, () => editCrossRef(getPos())),
  footnote: (node, v, getPos) => noteView(node, () => editNote(getPos())),
  contents: (node, v, getPos) => contentsView(node, () => editAtom(getPos(), openContents, 'Change contents list')),
  equation(node, v, getPos) {
    const status = h('span', { class: 'math-status' });
    const formula = h('div', { class: 'math-formula' }, node.attrs.latex || 'Empty equation');
    const dom = h('div', { class: 'doc-block math-block', 'data-id': node.attrs.id }, formula, status);
    call('check_equation', { latex: node.attrs.latex }).then((r) => {
      if (r.kind === 'equation' && !r.ok) {
        status.textContent = r.message || 'This equation has an error';
        dom.classList.add('has-error');
      }
    });
    dom.addEventListener('dblclick', () => openMath(dom.getBoundingClientRect(), { inline: false, latex: node.attrs.latex, pos: getPos() }));
    return { dom, ignoreMutation: () => true };
  },
  table_ref(node, v, getPos) {
    const choice = (attr, label, options) => {
      const list = h(
        'select',
        { class: 'mini-select', 'aria-label': label },
        options.map(([value, name]) => h('option', { value, selected: node.attrs[attr] === value }, name)),
      );
      list.addEventListener('change', () => setAttr(getPos, { [attr]: list.value }));
      return list;
    };
    const layout = choice('layout', 'Table layout', TABLE_LAYOUTS);
    const lines = choice('lines', 'Table lines', TABLE_LINES);
    const openInCalc = () => emit('open-table', { name: node.attrs.table, back: node.attrs.id });
    const open = h('button', { class: 'btn-subtle', type: 'button', onclick: openInCalc, title: 'Edit this table in Tables & Calc (or double-click the table)' }, 'Open in Calc');
    const body = h('div', { class: 'embed-body', dataset: { table: node.attrs.table }, title: 'Double-click to edit in Tables & Calc', ondblclick: openInCalc }, 'Loading table…');
    const dom = h(
      'div',
      { class: 'doc-block embed-frame', 'data-id': node.attrs.id },
      h('div', { class: 'embed-toolbar' }, h('strong', null, `Table · ${node.attrs.table}`), h('span', { class: 'spacer' }), layout, lines, open),
      body,
      captionInput(node, getPos, 'Table caption'),
    );
    renderTablePreview(node.attrs.table, body);
    return { dom, stopEvent: stopInside(dom), ignoreMutation: () => true };
  },
  chart_ref(node, v, getPos) {
    const place = placePicker('Chart', node, getPos);
    const width = h(
      'select',
      { class: 'mini-select', 'aria-label': 'Chart width' },
      [['full_margin', 'Full width'], ['half', 'Half width'], ['auto_landscape', 'Landscape page']].map(([value, label]) =>
        h('option', { value, selected: node.attrs.width === value }, label),
      ),
    );
    width.addEventListener('change', () => setAttr(getPos, { width: width.value }));
    const edit = h('button', { class: 'btn-subtle', type: 'button', onclick: () => emit('edit-chart', node.attrs.chart) }, 'Edit chart');
    const img = h('img', { class: `chart-img at-${node.attrs.place}`, alt: `Chart ${node.attrs.chart}`, dataset: { chart: node.attrs.chart } });
    const dom = h(
      'div',
      { class: 'doc-block embed-frame', 'data-id': node.attrs.id },
      h('div', { class: 'embed-toolbar' }, h('strong', null, 'Chart'), h('span', { class: 'spacer' }), place, width, edit),
      img,
      captionInput(node, getPos, 'Chart caption'),
    );
    blobFor(`chart:${node.attrs.chart}`, () =>
      call('chart_svg', { id: node.attrs.chart }).then((r) => (r.kind === 'chart' ? svgUrl(r.svg) : null)),
    ).then((url) => {
      if (url) img.src = url;
      else img.replaceWith(h('div', { class: 'embed-missing' }, 'This chart is missing.'));
    });
    return { dom, stopEvent: stopInside(dom), ignoreMutation: () => true };
  },
  image(node, v, getPos) {
    const img = h('img', { class: `doc-image at-${node.attrs.place}`, alt: node.attrs.alt });
    // Phase 10 part 4: a width set on the pages shows here too.
    if (node.attrs.width) img.style.width = `${node.attrs.width}%`;
    const alt = h('input', { class: 'caption-input', type: 'text', placeholder: 'Alt text (read aloud by screen readers)', value: node.attrs.alt, 'aria-label': 'Alt text' });
    alt.addEventListener('change', () => setAttr(getPos, { alt: alt.value.trim() }));
    const dom = h('div', { class: 'doc-block embed-frame', 'data-id': node.attrs.id }, h('div', { class: 'embed-toolbar' }, h('strong', null, 'Picture'), h('span', { class: 'spacer' }), placePicker('Picture', node, getPos)), img, alt, captionInput(node, getPos, 'Picture caption'));
    blobFor(`asset:${node.attrs.asset}`, () =>
      call('asset', { name: node.attrs.asset }).then((r) => (r.kind === 'image' ? base64Url(r.data_base64, r.mime) : null)),
    ).then((url) => {
      if (url) img.src = url;
      else img.replaceWith(h('div', { class: 'embed-missing' }, 'This picture is missing.'));
    });
    return { dom, stopEvent: stopInside(dom), ignoreMutation: () => true };
  },
  page_break(node) {
    return { dom: h('div', { class: 'doc-block page-break', 'data-id': node.attrs.id }, h('span', null, 'Page break')) };
  },
  column_break(node) {
    return { dom: h('div', { class: 'doc-block column-break', 'data-id': node.attrs.id }, h('span', null, 'Column break')) };
  },
};

/** The list that places a picture or chart across the column. */
function placePicker(what, node, getPos) {
  const select = h(
    'select',
    { class: 'mini-select', 'aria-label': `${what} place` },
    PLACES.map(([value, label]) => h('option', { value, selected: node.attrs.place === value }, label)),
  );
  select.addEventListener('change', () => setAttr(getPos, { place: select.value }));
  return select;
}

async function renderTablePreview(name, body) {
  const ov = await call('calc_overview');
  if (ov.kind !== 'calc_overview') return;
  store.overview = ov;
  const t = ov.tables.find((x) => x.name.toLowerCase() === name.toLowerCase());
  if (!t) {
    fill(body, h('div', { class: 'embed-missing' }, `There is no table named ${name} in Calc.`));
    return;
  }
  const rows = Math.min(t.rows, 8) + 1;
  const cells = await call('calc_cells', { sheet: t.sheet, top: t.header_row, left: t.left_col, rows, cols: t.columns.length });
  if (cells.kind !== 'calc_cells') return;
  // The cells' looks from Calc show here as in the PDF.
  const spanAt = spansIn(cells);
  const line = (row, r, tag) =>
    h(
      'tr',
      null,
      row.map((c, k) => {
        const span = spanAt(r, k);
        if (!span) return null; // under a merged cell
        return applyLook(h(tag, { class: tag === 'td' && c.kind === 'number' ? 'num' : null }, c.text), cells.cells, r, k, span);
      }),
    );
  const table = h(
    'table',
    { class: 'embed-table' },
    h('thead', null, line(cells.cells[0], 0, 'th')),
    h('tbody', null, cells.cells.slice(1).map((row, r) => line(row, r + 1, 'td'))),
  );
  fill(body, table, t.rows > 8 ? h('div', { class: 'embed-more' }, `${t.rows - 8} more rows in the PDF`) : null);
}

// ---------------------------------------------------------------- commands

const isMac = /Mac/.test(navigator.platform);

function currentBlock(state) {
  const $from = state.selection.$from;
  if (state.selection instanceof NodeSelection && state.selection.$from.depth === 1) {
    return { node: state.selection.node, pos: state.selection.from };
  }
  if ($from.depth < 2) return null;
  return { node: $from.node(2), pos: $from.before(2) };
}

/** The sidebar that block `id` is in (`sidebardoc.js`), or null. */
function sidebarOf(id) {
  const at = blockPosById(id);
  return at < 0 ? null : sidebarAt(view.state.doc, at);
}

function setBlockAttrs(attrs) {
  const b = currentBlock(view.state);
  if (!b) return;
  view.dispatch(view.state.tr.setNodeMarkup(b.pos, null, { ...b.node.attrs, ...attrs }));
  view.focus();
}

/** Sets the direction or the language of the block at the cursor. */
function setBlockLook(attrs) {
  const b = currentBlock(view.state);
  if (b) view.dispatch(blockSet(view.state, b, attrs));
  view.focus();
}

/** Aligns the selected paragraphs and headings. */
function alignSelected(align) {
  const tr = aligned(view.state, align, store.state?.styles);
  if (tr.docChanged) view.dispatch(tr);
  view.focus();
}

function applyStyle(value) {
  const b = currentBlock(view.state);
  const tr = b && kindSet(view.state, b, value);
  if (tr) view.dispatch(tr);
  view.focus();
}

function toggleList(ordered) {
  const b = currentBlock(view.state);
  if (b && (b.node.isTextblock || b.node.type === schema.nodes.list)) view.dispatch(listToggled(view.state, b, ordered));
  view.focus();
}

function splitListItem(state, dispatch) {
  const { $from, empty } = state.selection;
  if ($from.parent.type !== schema.nodes.item_text || !empty) return false;
  const item = $from.node($from.depth - 1);
  if ($from.parent.content.size === 0 && item.childCount === 1) {
    // Empty item: leave the list with a new paragraph after it.
    const listDepth = $from.depth - 2;
    const list = $from.node(listDepth);
    // Under another item: out from under it.
    if (list.type !== schema.nodes.list) return moveItemBy(false)(state, dispatch);
    if (dispatch) {
      const itemStart = $from.before($from.depth - 1);
      const listEnd = $from.after(listDepth);
      const tr = state.tr;
      tr.insert(listEnd, schema.nodes.paragraph.create());
      if (list.childCount > 1) tr.delete(itemStart, itemStart + item.nodeSize);
      else tr.delete($from.before(listDepth), listEnd);
      const pos = tr.mapping.map(listEnd);
      tr.setSelection(TextSelection.near(tr.doc.resolve(Math.min(pos + 1, tr.doc.content.size))));
      dispatch(tr.scrollIntoView());
    }
    return true;
  }
  if (dispatch) dispatch(state.tr.split($from.pos, 2).scrollIntoView());
  return true;
}

/** Enter in text. The paragraph after one with spacing of its own has it
 * too; after a heading comes a plain one. */
const enter = chainCommands(
  splitListItem,
  leaveSidebar,
  splitBlockAs((node, atEnd) => (atEnd && node.type === schema.nodes.paragraph && node.attrs.format ? { type: node.type, attrs: { format: node.attrs.format } } : null)),
);

/** Inserts (a table, chart, picture, equation, value, link, page break,
 * section) run through this (Phase 10 part 2), so with the pages on show
 * they go in at the caret on the pages: `pageedit.js` sets it. `kind` is
 * 'block' (goes after the caret's block), 'inline' (at the caret, in
 * text) or 'selection' (acts on the selected words). */
let insertRunner = (command) => command();
/** Where a popover for an insert opens (the caret on the pages), or null
 * for this editor's cursor. */
let insertRect = () => null;

export function setInsertRunner(run, rect) {
  insertRunner = run;
  insertRect = rect;
}

/** The screen box of the cursor an insert's popover opens at. */
function cursorRect() {
  return insertRect() || rectOf(view.coordsAtPos(view.state.selection.from));
}

/** A table, chart, picture or equation put in on a free-layout page gets a
 * frame of its own there: `canvasedit.js` sets it. It answers false when the
 * block is to go in the text; `ratio` is a picture's width to its height. */
let frameInserter = () => false;

export function setFrameInserter(insert) {
  frameInserter = insert;
}

function insertBlockAfter(node, ratio = 0) {
  if (!node.isTextblock && frameInserter(node, ratio)) return;
  insertRunner(() => insertBlockAfterNow(node), 'block');
}

function insertBlockAfterNow(given) {
  const { state } = view;
  const node = given.type.create({ ...given.attrs, id: newBlockId() }, given.content, given.marks);
  const b = currentBlock(state);
  let pos;
  if (b) pos = node.isTextblock ? b.pos + b.node.nodeSize : belowSidebar(state.doc, b.pos);
  else pos = state.doc.firstChild.nodeSize - 1;
  const before = state.doc.resolve(pos).nodeBefore;
  const tr = state.tr.insert(pos, node);
  const ids = [node.attrs.id];
  // Keep a paragraph after an embed so typing can continue.
  const after = pos + node.nodeSize;
  const $after = tr.doc.resolve(after);
  const lineAfter = !node.isTextblock && ($after.nodeAfter === null || !$after.nodeAfter.isTextblock);
  if (lineAfter) {
    ids.push(newBlockId());
    tr.insert(after, schema.nodes.paragraph.create({ id: ids[1] }));
  }
  // The core's command for it (gap 6), sent in place of the blocks.
  const ask = before && insertAsk(nodeToBlock(node));
  if (ask) tr.setMeta('ask', { cmd: 'insert', ...ask, after: before.attrs.id, ids, ...(lineAfter && { line_after: true }) });
  tr.setSelection(TextSelection.near(tr.doc.resolve(Math.min(after + 1, tr.doc.content.size))));
  view.dispatch(tr.scrollIntoView());
  view.focus();
}

/** Puts `blocks` (the app core's) in after the cursor's block, or in place
 * of an empty line, as one undo step; the cursor goes to their end. */
export function insertBlocks(blocks, label) {
  const nodes = Fragment.from(blocks.map((b) => blockToNode({ ...b, id: null })));
  insertRunner(() => {
    const { doc, tr } = view.state;
    const b = currentBlock(view.state);
    let from = doc.firstChild.nodeSize - 1;
    let to = from;
    if (b) {
      to = b.pos + b.node.nodeSize;
      from = b.node.type === schema.nodes.paragraph && !b.node.content.size ? b.pos : to;
    }
    tr.replaceWith(from, to, nodes);
    tr.setSelection(TextSelection.near(tr.doc.resolve(from + nodes.size), -1));
    view.dispatch(tr.setMeta('label', label).scrollIntoView());
    view.focus();
  }, 'block');
}

/** Puts `node` in at the cursor, in place of the selected words or, with
 * `after`, after them. */
function insertInline(node, after = false) {
  insertRunner(() => {
    const { tr, selection } = view.state;
    if (after && selection instanceof TextSelection) tr.setSelection(TextSelection.create(tr.doc, selection.to));
    view.dispatch(tr.replaceSelectionWith(node, !after).scrollIntoView());
    view.focus();
  }, 'inline');
}

function applyMark(type, attrs) {
  view.dispatch(wordsMarked(view.state, type, attrs));
  view.focus();
}

function clearFormatting() {
  view.dispatch(wordsCleared(view.state));
  view.focus();
}

/** Whether all the selected text (or what is typed next) is raised or
 * lowered as `value` says. */
function hasScript({ doc, selection, storedMarks }, value) {
  const { from, to, empty, $from } = selection;
  const has = (marks) => marks.some((m) => m.type === schema.marks.script && m.attrs.value === value);
  if (empty) return has(storedMarks || $from.marks());
  let all = true;
  doc.nodesBetween(from, to, (node) => {
    if (node.isText && !has(node.marks)) all = false;
  });
  return all;
}

const toggleScript = (value) => applyMark('script', hasScript(view.state, value) ? null : { value });

export const editorCommands = {
  bold: () => switchMark('bold')(view.state, view.dispatch),
  italic: () => switchMark('italic')(view.state, view.dispatch),
  underline: () => switchMark('underline')(view.state, view.dispatch),
  strike: () => switchMark('strike')(view.state, view.dispatch),
  superscript: () => toggleScript('super'),
  subscript: () => toggleScript('sub'),
  smallCaps: () => switchMark('small_caps')(view.state, view.dispatch),
  /** In tenths of a point; null for none. */
  letterSpacing: (tenths) => applyMark('letter_spacing', tenths ? { value: tenths } : null),
  clear: clearFormatting,
  style: applyStyle,
  /** The report's own style for words, by its id; null for none. */
  wordStyle: (id) => applyMark('own_style', id ? { id } : null),
  font: (v) => applyMark('font', v ? { value: v } : null),
  size: (v) => applyMark('size', v ? { value: Number(v) } : null),
  align: alignSelected,
  alignStart: () => alignSelected('start'),
  alignCenter: () => alignSelected('center'),
  alignEnd: () => alignSelected('end'),
  alignJustify: () => alignSelected('justify'),
  list: toggleList,
  /** Changes how the list here is marked (`changeList`), or makes one. */
  changeList: (to) => changeList(to)(view.state, view.dispatch),
  moveItem: (inwards) => moveItemBy(inwards)(view.state, view.dispatch),
  dir: () => {
    const b = currentBlock(view.state);
    if (!b) return;
    const next = { auto: 'ltr', ltr: 'rtl', rtl: 'auto' }[b.node.attrs.dir || 'auto'];
    setBlockLook({ dir: next });
    toast(`Text direction: ${next === 'auto' ? 'automatic' : next.toUpperCase()}`);
  },
  lang: (v) => setBlockLook({ lang: v || null }),
  pageBreak: () => insertBlockAfter(schema.nodes.page_break.create()),
  /** A divider line (Phase WP): an empty paragraph with a line below. */
  divider: () => insertBlockAfter(schema.nodes.paragraph.create({ format: DIVIDER })),
  columnBreak: () => {
    const sec = currentSection();
    if (!sec || !sec.node.attrs.columns) {
      toast('Set page columns for this section first (Layout > Columns).');
      return;
    }
    insertBlockAfter(schema.nodes.column_break.create());
  },
  /** Opens the page columns menu for the section the cursor is in. */
  columnsMenu: (e) => openColumnsMenu(e && e.currentTarget),
  /** 1 = no columns; 2 to 4 = that many columns with the gap in mm. */
  setColumns: (count, gapMm) => setSectionColumns(count, gapMm),
  /** Turns "Span columns" on or off for the block at the cursor. */
  toggleSpan: () => {
    const b = currentBlock(view.state);
    const sec = currentSection();
    if (!b || !sec) return;
    if (!sec.node.attrs.columns) {
      toast('This section has one column, so every block is already full width.');
      return;
    }
    const kind = spanRule(b.node);
    if (kind.fixed) {
      toast(kind.why);
      return;
    }
    const next = !spansColumns(b.node);
    // Back to the default when the choice matches it, so the file stays small.
    setBlockAttrs({ span: next === kind.byDefault ? null : next });
    toast(next ? 'This block now spans the columns' : 'This block now flows in the columns');
  },
  /** A symbol, with the look of the text round it. */
  symbol: (text) =>
    insertRunner(() => {
      view.dispatch(view.state.tr.insertText(text).scrollIntoView());
      view.focus();
    }, 'inline'),
  equation: (piece) => openMath(cursorRect(), { inline: false, latex: '', piece }),
  inlineMath: () => openMath(cursorRect(), { inline: true, latex: '' }),
  value: () => openValuePicker(),
  sparkline: () => openSparkline(null, (attrs) => insertInline(schema.nodes.sparkline.create(attrs))),
  citation: () => openCitation(null, (attrs) => insertInline(schema.nodes.citation.create(attrs))),
  bibliography: () => insertBlockAfter(schema.nodes.bibliography.create({ id: null, all: false })),
  markIndex: () => insertRunner(markIndex, 'selection'),
  index: () => insertBlockAfter(schema.nodes.index.create({ id: null })),
  /** A footnote or an endnote after the cursor or the selected words. */
  note: (endnote) => openNote({ inlines: [], endnote }, (attrs) => insertInline(schema.nodes.footnote.create(attrs), true), false),
  crossRef: () => openCrossRef(reportBlocks(), null, (attrs) => insertInline(schema.nodes.cross_ref.create(attrs))),
  contents: () => openContents({ list: 'headings' }, (attrs) => insertBlockAfter(schema.nodes.contents.create({ id: null, ...attrs })), false),
  table: (name) => insertBlockAfter(schema.nodes.table_ref.create({ table: name })),
  chart: (id, caption) => insertBlockAfter(schema.nodes.chart_ref.create({ chart: id, caption: caption ? [{ type: 'text', text: caption }] : [] })),
  image: async (asShapes = false) => {
    const r = await pickPicture(asShapes);
    if (!r) return;
    rememberPicture(r);
    insertBlockAfter(schema.nodes.image.create({ asset: r.asset, alt: '' }), r.height ? r.width / r.height : 0);
    absorb(await call('state'));
  },
  link: () => insertRunner(editLink, 'selection'),
  section: () => insertRunner(addSection, 'block'),
  /** A table block's `{ layout, lines }` (values in `TABLE_LAYOUTS` and
   * `TABLE_LINES`), set first to what `change` holds (Phase 10 part 2: the
   * pages' cell menu); null when the block is not a table. */
  tableLook: (id, change = {}) => {
    const at = blockPosById(id);
    const node = at >= 0 ? view.state.doc.nodeAt(at) : null;
    if (!node || node.type !== schema.nodes.table_ref) return null;
    const next = { layout: node.attrs.layout, lines: node.attrs.lines, ...change };
    if (next.layout !== node.attrs.layout || next.lines !== node.attrs.lines) {
      const label = next.lines !== node.attrs.lines ? 'Table lines' : 'Table layout';
      view.dispatch(view.state.tr.setNodeMarkup(at, null, { ...node.attrs, ...next }).setMeta('label', label));
    }
    return next;
  },
  /** A picture's or chart's block: `{ kind: 'image' | 'chart', width, place,
   * wrap, canWrap }` (a picture's percent of the column or null, a chart's
   * preset; 'left', 'center' or 'right'; whether text goes around it, and
   * whether it could where it is); null for any other block. With `change` (a
   * new `width`, `place` or `wrap`, see `figureAfter`), sets it first as one
   * undo step (Phase 10 part 4: the frame round it on the pages). */
  figure: (id, change = {}, shown = undefined) => {
    const at = blockPosById(id);
    const node = at >= 0 ? view.state.doc.nodeAt(at) : null;
    if (!node) return null;
    const kind = node.type === schema.nodes.image ? 'image' : node.type === schema.nodes.chart_ref ? 'chart' : null;
    if (!kind) return null;
    const { width, place, wrap } = node.attrs;
    const next = figureAfter(kind, { width, place, wrap }, change, shown);
    if (next.width !== width || next.place !== place || next.wrap !== wrap) {
      const tr = view.state.tr.setNodeMarkup(at, null, { ...node.attrs, ...next });
      const what = kind === 'image' ? 'picture' : 'chart';
      tr.setMeta('label', next.wrap !== wrap ? 'Wrap text' : next.place !== place ? `Place ${what}` : `Resize ${what}`);
      view.dispatch(tr);
    }
    const { canvas, columns } = view.state.doc.resolve(at).parent.attrs;
    return { kind, ...next, canWrap: !canvas && !(columns && columns.count > 1) };
  },
  /** Picture `id`'s look, `{ asset, crop, rotate, border, width }`
   * (`picturemodel.js`), or null for any other block. */
  picture: (id) => {
    const at = blockPosById(id);
    const node = at >= 0 ? view.state.doc.nodeAt(at) : null;
    if (!node || node.type !== schema.nodes.image) return null;
    const { asset, crop, rotate, border, width } = node.attrs;
    return { asset, crop, rotate, border, width };
  },
  /** A picture's alt text, set first to `text` when given. */
  altText: (id, text = null) => {
    const at = blockPosById(id);
    const node = at >= 0 ? view.state.doc.nodeAt(at) : null;
    if (!node || node.type !== schema.nodes.image) return null;
    if (text !== null && text !== node.attrs.alt) {
      view.dispatch(view.state.tr.setNodeMarkup(at, null, { ...node.attrs, alt: text }).setMeta('label', 'Alt text'));
    }
    return text ?? node.attrs.alt;
  },
  /** The table, picture or chart selected in this editor, as `{ kind:
   * 'table' | 'image' | 'chart', block }`, else null (Phase 13). */
  selectedBlock: () => {
    const { node } = view.state.selection;
    const kind = node && { table_ref: 'table', image: 'image', chart_ref: 'chart' }[node.type.name];
    return kind ? { kind, block: node.attrs.id } : null;
  },
  /** The block with this editor's cursor. */
  caretBlock: () => currentBlock(view.state)?.node.attrs.id ?? null,
  /** Sidebars, pull quotes and key figures (Phase 14), each by a block in
   * it. */
  sidebar: {
    /** The box block `id` is in, as in `sidebarmodel.js`, or null. */
    of: (id) => sidebarOf(id)?.box ?? null,
    /** Puts a new box after the block with the cursor; a quote takes the
     * selected words. */
    insert: (kind, color) => insertRunner(() => {
      const { state } = view;
      const b = currentBlock(state);
      if (!b) return;
      if (state.doc.resolve(b.pos).parent.attrs.canvas) toast('On a free-layout page, draw a text frame instead (Frame › Text).');
      else if (b.node.attrs.sidebar) toast('Put the cursor in the paragraph that the box should stand beside.');
      else {
        const { from, to } = state.selection;
        const words = kind === 'quote' && b.node.isTextblock ? state.doc.textBetween(from, to, ' ').trim() : '';
        const id = newBlockId();
        const tr = addSidebar(state, b.pos, kind, color, words, id);
        const core = boxKind(kind);
        // The core's command for it (gap 6): `{` in the words is the sign.
        const text = words.replace(/\{/g, '{{');
        if (core) tr.setMeta('ask', { cmd: 'insert', kind: core, after: b.node.attrs.id, ...(text && { text }), ...(core !== 'sidebar' && color && { color }), ids: [id] });
        view.dispatch(tr.scrollIntoView());
        view.focus();
      }
    }, 'block'),
    /** Changes how the box looks. */
    change: (id, change, label) => {
      const now = sidebarOf(id);
      if (now) view.dispatch(setSidebar(view.state, now, { ...now.box, ...change }, label));
    },
    /** Makes its text ordinary paragraphs. */
    release: (id) => {
      const now = sidebarOf(id);
      if (now) view.dispatch(setSidebar(view.state, now, null, 'Sidebar into the text'));
    },
    remove: (id) => {
      const now = sidebarOf(id);
      if (now) view.dispatch(removeSidebar(view.state, now));
    },
  },
  /** The name of the Calc table, or the id of the chart, that a block shows. */
  sourceOf: (id) => {
    const at = blockPosById(id);
    const attrs = at >= 0 ? view.state.doc.nodeAt(at).attrs : {};
    return attrs.table || attrs.chart || null;
  },
  newTable: () => emit('new-doc-table'),
  /** Selects a block by ID and scrolls to it; false if it is not there. */
  goToBlock: (id) => {
    const found = blockPosById(id);
    if (found < 0) return false;
    view.dispatch(view.state.tr.setSelection(NodeSelection.create(view.state.doc, found)).scrollIntoView());
    const dom = view.nodeDOM(found);
    if (dom && dom.scrollIntoView) dom.scrollIntoView({ block: 'center' });
    view.focus();
    return true;
  },
  /** Puts the cursor `offset` into a paragraph's or heading's text, or a
   * list item's (`slot`, from the page editor), or selects the block when
   * `offset` is null or the block holds no text; false if it is not
   * there. */
  placeCaret: (id, offset, slot = 'body') => {
    const there = slot.item ? textPos({ block: id, slot, offset }) : null;
    if (there !== null) {
      view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, there)).scrollIntoView());
      view.focus();
      return true;
    }
    const found = blockPosById(id);
    if (found < 0) return false;
    const node = view.state.doc.nodeAt(found);
    if (offset === null || offset === undefined || !node || !node.isTextblock) return editorCommands.goToBlock(id);
    const at = found + 1 + Math.max(0, Math.min(offset, node.content.size));
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, at)).scrollIntoView());
    view.focus();
    return true;
  },
  /** Moves the block at the cursor (a heading with its content) up or down. */
  moveBlock: (dir) => {
    const id = blockIdAt(view.state) || currentBlock(view.state)?.node.attrs.id;
    if (id) blockMoves.step(id, dir);
    view.focus();
  },
  /** The block the cursor is in (where Back to document returns to). */
  currentBlockId: () => blockIdAt(view.state),
};

// ---------------------------------------------------------------- typing on the pages

/** Where the page editor can type (Phase 9 parts 1 and 3): a place is
 * `{ block, slot, offset }`, `slot` being 'body' (a paragraph's or
 * heading's text), `{ item: path }` (a list item's text; `[2, 0]` is the
 * first item under the third) or 'caption'; `offset` counts as this
 * editor does. `textPlace` gives it for a resolved position; captions are
 * not editor text: see `pageText.caption`. */

/** The editor position of a text place, or null when it is not there.
 * `at` is where its block starts, when known. */
function textPos(place, at = blockPosById(place.block)) {
  const block = at >= 0 ? view.state.doc.nodeAt(at) : null;
  if (!block || place.offset === null || place.offset === undefined) return null;
  let text = null;
  let start = at + 1;
  const slot = place.slot || 'body';
  if (slot === 'body' && (block.type === schema.nodes.paragraph || block.type === schema.nodes.heading)) {
    text = block;
  } else if (slot.item && slot.item.length && block.type === schema.nodes.list) {
    // Walk the item path: into a list (or sublist), past the items before,
    // into the item; its first child is the text, its second the sublist.
    let list = block;
    for (const [n, index] of slot.item.entries()) {
      if (!list || index >= list.childCount) return null;
      for (let i = 0; i < index; i += 1) start += list.child(i).nodeSize;
      const item = list.child(index);
      start += 1;
      if (n === slot.item.length - 1) {
        text = item.firstChild;
        start += 1;
      } else {
        list = item.childCount > 1 ? item.child(1) : null;
        start += item.firstChild.nodeSize + 1;
      }
    }
  }
  if (!text || place.offset > text.content.size) return null;
  return start + place.offset;
}

/** The nodes whose caption the page editor can type in. */
const CAPTIONED = () => [schema.nodes.table_ref, schema.nodes.chart_ref, schema.nodes.image];

/** Phase 9 part 1: the page editor types into this editor's document (it
 * stays hidden), so every change takes the road the classic editor's do:
 * to the app core, into undo, onto the pages. A paragraph's, heading's or
 * list item's text, and (part 3) captions. */
export const pageText = {
  /** Selects from `anchor` to `head` (text places, see `textPlace`),
   * without focus or scrolling; false when either is not in such text. */
  select(anchor, head) {
    const a = textPos(anchor);
    const b = textPos(head);
    if (a === null || b === null) return false;
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, a, b)));
    return true;
  },
  /** The selection's two ends as text places, or null. */
  selection() {
    const sel = view.state.selection;
    if (!(sel instanceof TextSelection)) return null;
    const anchor = textPlace(sel.$anchor);
    const head = textPlace(sel.$head);
    return anchor && head ? { anchor, head } : null;
  },
  /** Types `text` over the selection. */
  insert(text) {
    typeIn(view, view.state.tr.insertText(text), text);
  },
  /** Backspace (`back`) or Delete, as in the classic editor: a letter, the
   * selection, or joining with the block next to it. False, with nothing
   * done, when that would leave the caret outside a paragraph's or
   * heading's text (next to a table, say). */
  remove(back) {
    // One letter inside the text: ProseMirror leaves that to the browser
    // (its commands only join blocks and delete selections), so do it
    // here. Backspace takes one character (a letter written with two
    // UTF-16 units goes whole), so a Bangla conjunct comes apart a key at
    // a time, as it was typed; Delete takes the whole letter after the
    // caret, joined letters and marks included (Phase 9 part 4).
    const sel = view.state.selection;
    if (sel instanceof TextSelection && sel.empty) {
      const $c = sel.$head;
      const inside = back ? $c.parentOffset > 0 : $c.parentOffset < $c.parent.content.size;
      if (inside) {
        const near = back
          ? view.state.doc.textBetween(Math.max($c.start(), $c.pos - 2), $c.pos, null, '\ufffc')
          : view.state.doc.textBetween($c.pos, Math.min($c.end(), $c.pos + 32), null, '\ufffc');
        const pair = near.length === 2 && /^[\ud800-\udbff][\udc00-\udfff]$/.test(near);
        const size = back ? (pair ? 2 : 1) : Math.max(1, firstLetterLength(near));
        view.dispatch(back ? view.state.tr.delete($c.pos - size, $c.pos) : view.state.tr.delete($c.pos, $c.pos + size));
        return true;
      }
    }
    if (atFrameEdge(view.state, back) || atSidebarEdge(view.state, back)) return true;
    const key = back ? 'Backspace' : 'Delete';
    return runInText(chainCommands(passGone(back ? -1 : 1), baseKeymap[key])) || removeMadeBeside(back);
  },
  /** Enter (Phase 9 part 2): splits the paragraph or heading at the caret
   * (over the selection); the caret goes to the start of the new one. In
   * a list (part 3) as in the classic editor: a new item, or on an empty
   * item the end of the list. */
  split() {
    wordEnds();
    const sel = view.state.selection;
    if (!sel.empty && sel.$from.parent.type === schema.nodes.item_text && !runInText(deleteSelection)) return false;
    return runInText(enter);
  },
  /** Tab, or with `back` Shift+Tab: at the start of a list item it moves
   * the item a level in or out; elsewhere Tab types a tab. */
  tab(back) {
    if (atItemStart(view.state)) return runInText(moveItemBy(!back));
    if (!back) this.insert('\t');
    return true;
  },
  /** Shift+Enter: a line break in the same paragraph. */
  lineBreak() {
    wordEnds();
    return runInText((state, dispatch) => {
      if (dispatch) dispatch(state.tr.replaceSelectionWith(schema.nodes.line_break.create()));
      return true;
    });
  },
  /** A table's, chart's or picture's caption as plain text (Phase 9 part
   * 3), or null when the block has none or the caption holds more than
   * plain text (the pages then leave it to the classic editor). */
  caption(block) {
    const at = blockPosById(block);
    const node = at >= 0 ? view.state.doc.nodeAt(at) : null;
    if (!node || !CAPTIONED().includes(node.type)) return null;
    const caption = node.attrs.caption || [];
    const plain = (i) => i.type === 'text' && (!i.marks || Object.keys(i.marks).length === 0);
    return caption.every(plain) ? caption.map((i) => i.text).join('') : null;
  },
  /** Sets a caption's text, as the classic editor's caption box does.
   * `label` names the change in Undo; without one it is typing. */
  setCaption(block, text, label = null) {
    const at = blockPosById(block);
    const node = at >= 0 ? view.state.doc.nodeAt(at) : null;
    if (!node || !CAPTIONED().includes(node.type)) return;
    view.dispatch(view.state.tr.setNodeMarkup(at, null, { ...node.attrs, caption: text ? [{ type: 'text', text }] : [] }).setMeta('label', label));
  },
};

/** The text from editor position `from` to `to`, one line for each
 * paragraph, item, caption and footnote, live values as shown: what the
 * status bar counts, as `count_words` counts the whole report. */
function rangeText(from, to) {
  const lines = [];
  const plain = (inlines) => inlines.map((i) => (i.type === 'text' ? i.text : i.type === 'data_pill' ? store.pills.get(i.reference) || '' : '')).join('');
  view.state.doc.nodesBetween(from, to, (node, pos) => {
    if (CAPTIONED().includes(node.type)) lines.push(plain(node.attrs.caption || []));
    if (!node.isTextblock) return true;
    let line = '';
    node.forEach((child, offset) => {
      const start = pos + 1 + offset;
      if (start >= to || start + child.nodeSize <= from) return;
      if (isDeleted(child)) return;
      if (child.isText) line += child.text.slice(Math.max(0, from - start), to - start);
      else if (child.type === schema.nodes.data_pill) line += store.pills.get(child.attrs.reference) || '';
      else if (child.type === schema.nodes.line_break) line += '\n';
      else if (child.type === schema.nodes.footnote) lines.push(plain(child.attrs.inlines));
    });
    lines.push(line);
    return false;
  });
  return lines.join('\n');
}

/** The text selected in this editor, '' for none; or, for the pages, the
 * text between two text places (null when one is not in this editor's
 * text). */
export function selectedText(anchor = null, head = null) {
  if (!anchor) {
    const sel = view.state.selection;
    return sel.empty || sel instanceof NodeSelection ? '' : rangeText(sel.from, sel.to);
  }
  const a = textPos(anchor);
  const b = textPos(head);
  return a === null || b === null ? null : rangeText(Math.min(a, b), Math.max(a, b));
}

/** Whether text that is deleted, as a tracked change, is between two text
 * places. */
export function deletedBetween(anchor, head) {
  const a = textPos(anchor);
  const b = textPos(head);
  let any = false;
  if (a === null || b === null) return any;
  view.state.doc.nodesBetween(Math.min(a, b), Math.max(a, b), (node) => {
    any = any || isDeleted(node);
    return !any;
  });
  return any;
}

// ---------------------------------------------------------------- find and replace

/** Shows the decorations last given it (a transaction's meta `key`), which
 * move with the text until the next ones. */
function marksPlugin(key) {
  return new Plugin({
    key,
    state: {
      init: () => DecorationSet.empty,
      apply: (tr, marks) => tr.getMeta(key) || marks.map(tr.mapping, tr.doc),
    },
    props: { decorations: (state) => key.getState(state) },
  });
}

/** What a search found (`reportFind.mark`). */
const findKey = new PluginKey('find');
const findPlugin = marksPlugin(findKey);

/** Phase 11: where matches of the app core's `find` are in this editor. */
export const reportFind = {
  /** Each match's `{ from, to, whole }`, or null when it is gone. A match
   * in a caption or a footnote gives the block or the footnote (`whole`),
   * as neither is text of its own here. */
  spots(places) {
    const blocks = new Map();
    view.state.doc.forEach((sec, off) => sec.forEach((b, o) => blocks.set(b.attrs.id, off + 1 + o)));
    return places.map((p) => {
      const at = blocks.get(p.block);
      if (at === undefined) return null;
      if (p.slot === 'caption') return { from: at, to: at + view.state.doc.nodeAt(at).nodeSize, whole: true };
      const pos = (offset) => textPos({ block: p.block, slot: p.slot, offset }, at);
      const note = p.footnote !== undefined;
      const from = pos(note ? p.footnote : p.start);
      const to = note ? from + 1 : pos(p.end);
      return from === null || to === null ? null : { from, to, whole: note };
    });
  },
  /** Where the selection starts: a search goes on from there. */
  start: () => view.state.selection.from,
  selected() {
    const sel = view.state.selection;
    return sel instanceof TextSelection ? view.state.doc.textBetween(sel.from, sel.to, '\n', '\ufffc') : '';
  },
  /** Marks the matches, `current` stronger; `go` also selects that one and
   * scrolls to it. An empty list takes the marks off. */
  mark(places, current, go) {
    const spots = reportFind.spots(places);
    const { doc, tr } = view.state;
    const marks = spots.flatMap((s, i) => {
      if (!s) return [];
      const look = { class: i === current ? 'found found-now' : 'found' };
      return [s.whole ? Decoration.node(s.from, s.to, look) : Decoration.inline(s.from, s.to, look)];
    });
    tr.setMeta(findKey, DecorationSet.create(doc, marks));
    const now = go && spots[current];
    if (now) tr.setSelection(now.whole ? NodeSelection.create(doc, now.from) : TextSelection.create(doc, now.from, now.to));
    view.dispatch(tr);
    // The keyboard is in the find bar, so the editor won't scroll itself.
    const el = now && view.dom.querySelector('.found-now');
    if (el) el.scrollIntoView({ block: 'center' });
  },
  /** Selects the words at `place` and brings them on screen; without one,
   * the block `id`. */
  go(place, id) {
    const [spot] = place ? reportFind.spots([place]) : [];
    if (!spot || spot.whole) return editorCommands.goToBlock(id);
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, spot.from, spot.to)));
    const { node } = view.domAtPos(spot.from);
    (node.nodeType === Node.TEXT_NODE ? node.parentElement : node).scrollIntoView({ block: 'center' });
    view.focus();
    return true;
  },
};

// ---------------------------------------------------------------- typing and what checks it

/** Phase 11 part 5: where letters were just typed (the cursor after them);
 * null once the cursor moves or anything else changes. */
let typedAt = null;

/** The one road for typed letters, from the keyboard here or on the pages
 * (not a paste, a caption or a table cell): `tr` puts `text` in. The store
 * event 'typed' then tells whoever acts on typing (`autocorrect.js`); a
 * change they make is an undo step of its own when it has a `label`. */
function typeIn(v, tr, text) {
  v.dispatch(tr);
  typedAt = v.state.selection.head;
  emit('typed', text);
}

/** Enter comes next: a word before the cursor has ended ('typed' with a
 * line end). */
function wordEnds() {
  if (view.state.selection instanceof TextSelection && view.state.selection.empty) emit('typed', '\n');
}

/** AutoCorrect's last change: the document after it, and where the cursor
 * was before it. */
let lastCorrection = null;

/** Phase 11 part 5: what `autocorrect.js` does to the text being typed. */
export const reportTyping = {
  /** The text before the cursor in its paragraph, at most `most` letters
   * (anything that is not text, and each deleted letter, is U+FFFC, a line
   * break a line end), and whether the paragraph is set to Arabic. */
  before(most) {
    const { $head } = view.state.selection;
    const { lang, dir } = $head.node(2).attrs;
    const at = $head.parentOffset;
    let text = '';
    $head.parent.nodesBetween(0, at, (node) => {
      if (node.isText && !isDeleted(node)) text += node.text;
      else text += node.type === schema.nodes.line_break ? '\n' : '\ufffc'.repeat(node.nodeSize);
    });
    return {
      text: text.slice(Math.max(0, at - most), at),
      arabic: lang ? lang === 'ar' : dir === 'rtl',
    };
  },
  /** Makes `changes`, `{ back, length, put }` in reading order: `length`
   * letters, from `back` before the cursor, become `put`. One undo step. */
  correct(changes, label) {
    const caret = view.state.selection.head;
    const { tr } = view.state;
    for (const { back, length, put } of [...changes].reverse()) tr.insertText(put, caret - back, caret - back + length);
    view.dispatch(tr.setMeta('label', label));
    typedAt = view.state.selection.head;
    lastCorrection = { after: view.state.doc, caret };
  },
};

/** The underlines of the checks (`reportProof.mark`). They move with the
 * text; the word being typed waits for its own. */
const proofKey = new PluginKey('proof');
const proofPlugin = new Plugin({
  key: proofKey,
  state: {
    init: () => DecorationSet.empty,
    apply: (tr, marks) => tr.getMeta(proofKey) || marks.map(tr.mapping, tr.doc),
  },
  props: {
    decorations(state) {
      const marks = proofKey.getState(state);
      const { head } = state.selection;
      return head === typedAt ? marks.remove(marks.find(head, head).filter((d) => d.to === head)) : marks;
    },
    handleTextInput(v, from, to, text, insert) {
      typeIn(v, insert(), text);
      return true;
    },
  },
});

/** Phase 11 part 5: what `proofing.js` asks of this editor's document.
 * Issues are the app core's (`proofread`). */
export const reportProof = {
  /** The blocks that differ from those in `checked` (a Map of block id to
   * `{ node }`), as `{ id, node }`; those gone from the report are taken
   * out of it. */
  changed(checked) {
    const out = [];
    const here = new Set();
    view.state.doc.forEach((sec) =>
      sec.forEach((node) => {
        const { id } = node.attrs;
        here.add(id);
        const before = checked.get(id);
        if (!before || (before.node !== node && !before.node.eq(node))) out.push({ id, node });
      }),
    );
    for (const id of checked.keys()) if (!here.has(id)) checked.delete(id);
    return out;
  },
  /** Every block's id, from the one at editor position `from` on, round the
   * end of the report. */
  blocksFrom(from) {
    const before = [];
    const after = [];
    view.state.doc.forEach((sec, off) =>
      sec.forEach((node, o) => (off + 1 + o + node.nodeSize > from ? after : before).push(node.attrs.id)),
    );
    return [...after, ...before];
  },
  /** Underlines `issues`, in place of those before. */
  mark(issues) {
    const { doc, tr } = view.state;
    const spots = reportFind.spots(issues.map((i) => i.at));
    const marks = spots.flatMap((s, i) => {
      if (!s) return [];
      const issue = issues[i];
      const look = { class: `proof proof-${issue.kind}${s.whole ? ' proof-whole' : ''}` };
      return [s.whole ? Decoration.node(s.from, s.to, look, { issue }) : Decoration.inline(s.from, s.to, look, { issue })];
    });
    view.dispatch(tr.setMeta(proofKey, DecorationSet.create(doc, marks)));
  },
  /** The issue at a point on screen, with its place as the text is now, or
   * null. */
  at(clientX, clientY) {
    const hit = view.posAtCoords({ left: clientX, top: clientY });
    const mark = hit && proofKey.getState(view.state).find(hit.pos, hit.pos)[0];
    if (!mark) return null;
    const { issue } = mark.spec;
    const place = textPlace(view.state.doc.resolve(mark.from));
    // A caption or a footnote is marked whole: its issue names the place.
    return place && issue.at.footnote === undefined
      ? { ...issue, at: { block: place.block, slot: place.slot, start: place.offset, end: place.offset + mark.to - mark.from } }
      : issue;
  },
  /** Puts `text` in place of the issue's; false, with nothing done, when
   * its text is not (or no longer) there. */
  put(issue, text, label) {
    const [s] = reportFind.spots([issue.at]);
    if (!s || s.whole || view.state.doc.textBetween(s.from, s.to, '\n', '\ufffc') !== issue.text) return false;
    view.dispatch(view.state.tr.insertText(text, s.from, s.to).setMeta('label', label));
    return true;
  },
  /** Where letters were just typed, as a text place, or null. */
  typedAt: () => (typedAt === null ? null : textPlace(view.state.doc.resolve(typedAt))),
};

// ---------------------------------------------------------------- comments

/** The comments' words, and those of the one being written. */
const commentsKey = new PluginKey('comments');
const commentsPlugin = marksPlugin(commentsKey);
const draftKey = new PluginKey('comment-draft');
const draftPlugin = marksPlugin(draftKey);

/** The text from `from` to `to` in one paragraph or item, as the pages find
 * it. */
function wordsPlace(from, to) {
  const at = textPlace(view.state.doc.resolve(from));
  return at && { block: at.block, slot: at.slot, start: at.offset, end: at.offset + to - from };
}

/** Phase TC: what `comments.js` does to the report, whichever editor is on
 * show. */
export const reportComments = {
  /** Where the words with comments are: `{ ids, from, to, place }`, a
   * stretch for each piece of text, in reading order. */
  words() {
    const out = [];
    view.state.doc.descendants((node, pos) => {
      if (!node.isText) return;
      const ids = node.marks.filter((m) => m.type === schema.marks.comment).map((m) => m.attrs.id);
      if (ids.length) out.push({ ids, from: pos, to: pos + node.nodeSize, place: wordsPlace(pos, pos + node.nodeSize) });
    });
    return out;
  },
  /** Where each block starts, by its id. */
  blocks() {
    const out = new Map();
    view.state.doc.forEach((sec, off) => sec.forEach((b, o) => out.set(b.attrs.id, off + 1 + o)));
    return out;
  },
  /** Starts a comment on the selected words, on the word at the cursor, or
   * on the whole of `block`; false when there is nothing to put it on. */
  start(block = null) {
    const { doc, selection } = view.state;
    let from = null;
    let to = null;
    if (!block && selection instanceof TextSelection) {
      ({ from, to } = selection);
      if (selection.empty) {
        const text = selection.$head.parent.textBetween(0, selection.$head.parent.content.size, '', '\ufffc');
        const start = selection.$head.start();
        const back = /[\p{L}\p{M}\p{N}\u200c\u200d]*$/u.exec(text.slice(0, from - start))[0].length;
        const on = /^[\p{L}\p{M}\p{N}\u200c\u200d]*/u.exec(text.slice(from - start))[0].length;
        from -= back;
        to += on;
      }
    }
    const spec = { id: block || currentBlock(view.state)?.node.attrs.id };
    if (!spec.id || placeholderIds.has(spec.id)) return false;
    let mark;
    if (from !== null && doc.textBetween(from, to).trim()) mark = Decoration.inline(from, to, { class: 'comment-on comment-now' }, { ...spec, words: true });
    else {
      const at = blockPosById(spec.id);
      mark = Decoration.node(at, at + doc.nodeAt(at).nodeSize, { class: 'comment-on comment-now' }, spec);
    }
    view.dispatch(view.state.tr.setMeta(draftKey, DecorationSet.create(doc, [mark])));
    return true;
  },
  /** What the comment being written is on now: `{ from, spots }` (as
   * `words` gives them) or `{ from, block }`; null when that is gone. */
  draft() {
    const [mark] = draftKey.getState(view.state).find();
    if (!mark) return null;
    const { id, words } = mark.spec;
    if (!words) return { from: mark.from, block: id };
    const spots = [];
    view.state.doc.nodesBetween(mark.from, mark.to, (node, pos) => {
      if (!node.isTextblock) return;
      const from = Math.max(mark.from, pos + 1);
      const to = Math.min(mark.to, pos + 1 + node.content.size);
      if (from < to) spots.push({ from, to, place: wordsPlace(from, to) });
    });
    return { from: mark.from, spots };
  },
  dropDraft: () => view.dispatch(view.state.tr.setMeta(draftKey, DecorationSet.empty)),
  /** Puts the comment being written in the report, as one undo step; false
   * when its words are gone. */
  add(comment) {
    const [mark] = draftKey.getState(view.state).find();
    if (!mark) return false;
    const { doc, tr } = view.state;
    const { words } = mark.spec;
    if (words) tr.addMark(mark.from, mark.to, schema.marks.comment.create({ id: comment.id }));
    const block = words ? doc.resolve(mark.from).node(2).attrs.id : mark.spec.id;
    tr.setMeta(draftKey, DecorationSet.empty).setMeta('label', 'Comment');
    view.dispatch(tr.setMeta('commands', [{ op: 'add_comment', comment: { ...comment, block } }]));
    return true;
  },
  change(comment, label) {
    view.dispatch(view.state.tr.setMeta('label', label).setMeta('commands', [{ op: 'replace_comment', comment }]));
  },
  remove(id) {
    const { tr } = view.state;
    for (const w of reportComments.words()) if (w.ids.includes(id)) tr.removeMark(w.from, w.to, schema.marks.comment.create({ id }));
    view.dispatch(tr.setMeta('label', 'Delete comment').setMeta('commands', [{ op: 'remove_comment', comment: id }]));
  },
  /** Colours `spots` (`{ from, to, now }`; `to` null: the whole block) in
   * this editor, in place of those before. */
  mark(spots) {
    const { doc, tr } = view.state;
    const marks = spots.map(({ from, to, now }) => {
      const look = { class: now ? 'comment-on comment-now' : 'comment-on' };
      return to === null ? Decoration.node(from, from + doc.nodeAt(from).nodeSize, look) : Decoration.inline(from, to, look);
    });
    view.dispatch(tr.setMeta(commentsKey, DecorationSet.create(doc, marks)));
  },
  /** The screen box of what is at editor position `pos`. */
  box(pos, whole) {
    return whole ? view.nodeDOM(pos)?.getBoundingClientRect() : view.coordsAtPos(pos);
  },
};

// ---------------------------------------------------------------- lists

const listsOf = (doc) => doc.content.content.flatMap((section) => section.content.content.filter((b) => b.type === schema.nodes.list));

/** What stands before each item (`data-marker`, shown by app.css), as on
 * the pages. Worked out again only when a list changed. */
const listPlugin = new Plugin({
  key: new PluginKey('lists'),
  state: {
    init: (_config, { doc }) => ({ lists: listsOf(doc), marks: markLists(doc) }),
    apply(tr, was) {
      if (!tr.docChanged) return was;
      const lists = listsOf(tr.doc);
      const same = lists.length === was.lists.length && lists.every((l, i) => l === was.lists[i]);
      return { lists, marks: same ? was.marks.map(tr.mapping, tr.doc) : markLists(tr.doc) };
    },
  },
  props: {
    decorations(state) {
      return this.getState(state).marks;
    },
  },
});

const markLists = (doc) => DecorationSet.create(doc, itemMarkers(doc).map(({ pos, size, text }) => Decoration.node(pos, pos + size, { 'data-marker': text })));

// ---------------------------------------------------------------- hidden marks

const hiddenKey = new PluginKey('hidden');
const hiddenPlugin = marksPlugin(hiddenKey);

/** The blocks on or near the screen in this editor, as `{ node, pos }`. */
export function blocksOnScreen() {
  const screen = $('classic-editor').getBoundingClientRect();
  const near = screen.height;
  const out = [];
  view.state.doc.forEach((sec, off) =>
    sec.forEach((node, o) => {
      const pos = off + 1 + o;
      const box = view.nodeDOM(pos)?.getBoundingClientRect?.();
      if (box && box.bottom >= screen.top - near && box.top <= screen.bottom + near) out.push({ node, pos });
    }),
  );
  return out;
}

const lineBreakSign = () => h('span', { class: 'hidden-line', 'aria-hidden': 'true' }, '↵');

/** Phase 11 part 6: the spaces and line breaks shown in this editor. */
export const reportHidden = {
  /** Marks those in `blocks` (`blocksOnScreen`), in place of those before. */
  mark(blocks) {
    const marks = [];
    for (const { node, pos } of blocks) {
      node.descendants((child, offset) => {
        const at = pos + 1 + offset;
        if (child.type === schema.nodes.line_break) marks.push(Decoration.widget(at, lineBreakSign, { side: -1, ignoreSelection: true, key: 'line' }));
        if (!child.isText) return;
        for (const { index, 0: c } of child.text.matchAll(/[ \u00a0]/g)) {
          marks.push(Decoration.inline(at + index, at + index + 1, { class: c === ' ' ? 'hidden-space' : 'hidden-space fixed' }));
        }
      });
    }
    const { doc, tr } = view.state;
    view.dispatch(tr.setMeta(hiddenKey, DecorationSet.create(doc, marks)));
  },
};

/** The paste on its way to the core: the letters typed since, which go in
 * after it. Null between pastes. */
let pasteUnderWay = null;
let pastes = 0;

/** What `pasting.js` does to the report, whichever editor is on show. */
export const reportPaste = {
  /** Has the core put `clip` (the fields of its `paste` command, or a promise
   * of them) in at the selection, as `look` says, and shows what it made of it. Answers what
   * `takeBack` needs, or null when nothing went in. */
  async insert(clip, look) {
    if (pasteUnderWay) return null;
    pasteUnderWay = { typed: '' };
    const { from, to } = view.state.selection;
    const coalesce = `paste:${(pastes += 1)}`;
    const place = pastePlace(coalesce);
    const [gen, sent] = [generation, view.state.doc];
    const resp = await Promise.resolve(clip)
      .then((fields) => callInOrder('paste', { ...fields, look, coalesce, ...place.to }))
      .catch((e) => ({ kind: 'error', message: `This could not be pasted: ${e.message || e}` }));
    const { typed } = pasteUnderWay;
    pasteUnderWay = null;
    if (resp.kind === 'pasted') await showPasted(resp, place, gen === generation && sent === view.state.doc);
    if (typed) view.dispatch(view.state.tr.insertText(typed));
    if (resp.kind !== 'pasted') {
      toast(resp.message, 'error');
      if (place.cut) await undo();
      return null;
    }
    if (place.taken) removeBlock(place.taken, coalesce);
    if (resp.left_out) toast(resp.left_out.join(' '), 'error');
    else if (resp.notes) toast(resp.notes.join(' '));
    return { from, to, doc: view.state.doc };
  },
  /** Whether nothing has changed since that paste. */
  unchanged: (done) => view !== null && view.state.doc === done.doc,
  /** Undoes that paste and selects what was selected before it. */
  async takeBack(done) {
    if (!reportPaste.unchanged(done) || !(await undo())) return false;
    const { doc, tr } = view.state;
    const at = (pos) => doc.resolve(Math.min(pos, doc.content.size));
    view.dispatch(tr.setSelection(TextSelection.between(at(done.from), at(done.to))));
    return true;
  },
  focus: () => view.focus(),
};

/** Where a paste goes, for the core: `to` is that part of the command, and
 * `block` the one it goes into or after. A table or picture that is selected
 * gives way to it afterwards (`taken`). Words selected over more than one
 * paragraph are taken out first (`cut`), in the same undo step (`coalesce`)
 * unless the paste makes tables. */
function pastePlace(coalesce) {
  const { selection } = view.state;
  if (selection instanceof NodeSelection && selection.$from.depth === 1) {
    const { id } = selection.node.attrs;
    return { to: { after: id }, block: id, taken: id };
  }
  let cut = false;
  if (!selection.$from.sameParent(selection.$to) || !textPlace(selection.$from)) {
    cut = !selection.empty;
    deleteSelection(view.state, (tr) => view.dispatch(tr.setMeta('label', 'Paste').setMeta('coalesce', coalesce)));
  }
  let { $from, $to } = view.state.selection;
  if (!textPlace($from)) {
    // Beside a table: the nearest text.
    view.dispatch(view.state.tr.setSelection(TextSelection.near($from)));
    ({ $from, $to } = view.state.selection);
  }
  const { block, slot, offset } = textPlace($from);
  if (placeholderIds.delete(block)) {
    // The core doesn't have this empty line yet.
    sendChanges(view.state, 'Paste', { coalesce });
  }
  return { to: { at: { block, slot, start: offset, end: offset + $to.pos - $from.pos } }, block, cut };
}

/** Shows what a paste made: its blocks in the place of the one it went into,
 * or after it, and the cursor at its end. `same`: this editor still shows
 * what the core pasted into. */
async function showPasted({ blocks, end, state }, { block, to }, same) {
  const pos = blockPosById(block);
  const nodes = blocks.map(blockToNode);
  let after = null;
  if (same && pos >= 0 && !view.state.doc.resolve(pos).parent.attrs.canvas) {
    const { tr } = view.state;
    const past = pos + tr.doc.nodeAt(pos).nodeSize;
    tr.replaceWith(to.after ? past : pos, past, nodes);
    view.dispatch(tr.setMeta('remote', true));
    synced = snapshot(view.state.doc).map((s) => ({ ...s, blocks: s.blocks.filter((b) => !placeholderIds.has(b.id)) }));
    absorb({ state });
    emit('document-changed');
    schedulePills();
  } else {
    await reloadDocument();
  }
  if (end) after = textPos({ block: end.block, slot: end.slot, offset: end.start });
  const { doc, tr } = view.state;
  if (after === null) {
    // After a table or picture: the text that follows it.
    const last = blockPosById(blocks.at(-1).id);
    const node = doc.nodeAt(last);
    after = node.isTextblock ? last + 1 : last + node.nodeSize;
  }
  view.dispatch(tr.setSelection(TextSelection.near(doc.resolve(Math.min(after, doc.content.size)))).scrollIntoView());
  if (blocks.some((b) => b.content.type === 'table')) emit('calc-changed', 'document');
}

function removeBlock(id, coalesce) {
  const pos = blockPosById(id);
  if (pos >= 0) view.dispatch(view.state.tr.delete(pos, pos + view.state.doc.nodeAt(pos).nodeSize).setMeta('label', 'Paste').setMeta('coalesce', coalesce));
}

/** Blocks dragged to another place, with IDs of their own there. */
function withNewIds(slice) {
  const blocks = [];
  slice.content.forEach((node) => blocks.push('id' in node.attrs && node.type !== schema.nodes.section ? node.type.create({ ...node.attrs, id: null }, node.content, node.marks) : node));
  return new Slice(Fragment.from(blocks), slice.openStart, slice.openEnd);
}

/** Where a menu opens for the cursor: on the pages or in this editor. */
export function caretBox() {
  return cursorRect();
}

/** Keeps an imported picture's data for this editor's own view of it. */
function rememberPicture(r) {
  blobUrls.set(`asset:${r.asset}`, base64Url(r.data_base64, r.mime));
}

/** The Home tab's formatting (Phase 9 part 3) runs through this, so with
 * the pages on show it acts on their selection: `pageedit.js` sets it. */
let formatRunner = (command) => command();

export function setFormatRunner(run) {
  formatRunner = run;
}

function format(command) {
  formatRunner(command);
}

/** Runs a change to the selection's text (`quickedit.js`) as formatting is
 * run: on the pages, on what is selected there. */
export const formatSelection = format;

/** Moves (or with `copy` copies) the selected text to a position, for text
 * dragged in this editor or on the pages: `quickedit.js` sets it. */
let dropRunner = () => false;

export function setDropRunner(run) {
  dropRunner = run;
}

/** Drops the text selected in this editor at a text place. */
export function dropAt(place, copy) {
  const at = textPos(place);
  return at !== null && dropRunner(view, at, copy);
}

/** Runs `command` on the editor unless it would leave the caret outside
 * text the pages can edit (next to a table, say): then false, with
 * nothing done. True when it ran or had nothing to do. */
function runInText(command) {
  let tr = null;
  if (!command(view.state, (t) => (tr = t)) || !tr) return true;
  const after = tr.selection;
  if (!(after instanceof TextSelection) || !after.empty || !textPlace(after.$head)) return false;
  view.dispatch(tr);
  return true;
}

function rectOf(c) {
  return { left: c.left, right: c.right, top: c.top, bottom: c.bottom };
}

// ---------------------------------------------------------------- plugins

function triggerRules() {
  return inputRules({
    rules: [
      new InputRule(/^(#{1,6})\s$/, (state, match, start, end) => headingRule(state, start, end, match[1].length)),
      new InputRule(/^[-*]\s$/, (state, match, start, end) => listRule(state, start, end, false)),
      new InputRule(/^(1[.)]|\(1\)|[ai]\)|\([ai]\))\s$/, (state, match, start, end) => listRule(state, start, end, true, match[1])),
    ],
  });
}

function headingRule(state, start, end, level) {
  const $s = state.doc.resolve(start);
  if ($s.parent.type !== schema.nodes.paragraph) return null;
  const tr = state.tr.delete(start, end);
  const pos = $s.before();
  const node = tr.doc.nodeAt(pos);
  return tr.setNodeMarkup(pos, schema.nodes.heading, { ...keptAttrs(node), align: node.attrs.align, level });
}

function listRule(state, start, end, ordered, marker = null) {
  const $s = state.doc.resolve(start);
  if ($s.parent.type !== schema.nodes.paragraph || $s.depth !== 2) return null;
  const para = $s.parent;
  const pos = $s.before();
  const rest = para.content.cut(end - $s.start());
  const tr = state.tr.replaceWith(pos, pos + para.nodeSize, listOf(para, ordered, rest, cleanLook({ markers: marker && [marker] }, ordered)));
  return tr.setSelection(TextSelection.near(tr.doc.resolve(pos + 3)));
}

function plugins() {
  const mod = (k) => (isMac ? `Cmd-${k}` : `Ctrl-${k}`);
  return [
    triggerRules(),
    keymap({
      'Mod-b': switchMark('bold'),
      'Mod-i': switchMark('italic'),
      'Mod-u': switchMark('underline'),
      'Mod-l': () => (editorCommands.alignStart(), true),
      'Mod-e': () => (editorCommands.alignCenter(), true),
      'Mod-r': () => (editorCommands.alignEnd(), true),
      'Mod-j': () => (editorCommands.alignJustify(), true),
      'Mod-=': () => (editorCommands.subscript(), true),
      'Shift-Mod-=': () => (editorCommands.superscript(), true),
      'Mod-z': () => {
        undo();
        return true;
      },
      'Shift-Mod-z': () => {
        redo();
        return true;
      },
      [mod('y')]: () => {
        redo();
        return true;
      },
      'Mod-k': () => {
        editLink();
        return true;
      },
      // Move the block (a heading with its content) up or down.
      'Alt-Shift-ArrowUp': () => {
        const id = blockIdAt(view.state) || currentBlock(view.state)?.node.attrs.id;
        if (id) blockMoves.step(id, -1);
        return true;
      },
      'Alt-Shift-ArrowDown': () => {
        const id = blockIdAt(view.state) || currentBlock(view.state)?.node.attrs.id;
        if (id) blockMoves.step(id, 1);
        return true;
      },
      'Mod-Enter': () => {
        editorCommands.pageBreak();
        return true;
      },
      'Shift-Mod-Enter': () => {
        editorCommands.columnBreak();
        return true;
      },
      'Shift-Enter': afterWord(
        chainCommands(exitCode, (state, dispatch) => {
          if (dispatch) dispatch(state.tr.replaceSelectionWith(schema.nodes.line_break.create()).scrollIntoView());
          return true;
        }),
      ),
      Enter: afterWord(enter),
      Backspace: chainCommands((state) => atFrameEdge(state, true) || atSidebarEdge(state, true), passGone(-1)),
      Delete: chainCommands((state) => atFrameEdge(state, false) || atSidebarEdge(state, false), passGone(1)),
      // Phase WP: a tab in a paragraph goes to its next tab stop.
      // At the start of a list item, it moves the item in, as in Word.
      Tab: (state, dispatch) => {
        if (atItemStart(state)) return moveItemBy(true)(state, dispatch) || true;
        if (state.selection.$from.parent.type !== schema.nodes.paragraph) return false;
        if (dispatch) dispatch(state.tr.insertText('\t').scrollIntoView());
        return true;
      },
      'Shift-Tab': (state, dispatch) => atItemStart(state) && (moveItemBy(false)(state, dispatch) || true),
    }),
    keymap(baseKeymap),
    idPlugin,
    canvasPlugin({ waits: emptyLines.is, refuse: toast }),
    sidebarPlugin,
    columnsPlugin,
    pagesPlugin,
    findPlugin,
    proofPlugin,
    commentsPlugin,
    draftPlugin,
    hiddenPlugin,
    listPlugin,
    new Plugin({
      view: () => ({
        update: (v, prev) => {
          updateBubble(v, prev);
          updateEmptyLine(v);
          updateFormatStrip(v);
        },
      }),
    }),
  ];
}

/** Runs a key's `command` once AutoCorrect has seen the word before it. */
function afterWord(command) {
  return (_state, dispatch, v) => {
    wordEnds();
    return command(v.state, dispatch, v);
  };
}

/** The edit `tr` as a tracked change while changes are tracked. */
function withTracking(tr) {
  if (!tr.docChanged || tr.getMeta('remote')) return tr;
  const who = trackingBy();
  try {
    return who ? tracked(tr, view.state, who) : untracked(tr, view.state);
  } catch (e) {
    // Better an edit that is not tracked than none.
    console.error(e);
    if (who) toast('That change could not be tracked. It was made as usual.', 'error');
    return tr;
  }
}

/** `views` with a sign on each block that was put in or taken out. */
function trackedViews(views) {
  const signed = (make) => (node, ...rest) => {
    const made = make(node, ...rest);
    for (const [name, value] of Object.entries(node.isBlock ? trackAttrs(node) : {})) if (value !== null) made.dom.setAttribute(name, value);
    return made;
  };
  return Object.fromEntries(Object.entries(views).map(([name, make]) => [name, signed(make)]));
}

function mount(state) {
  const target = $('editor');
  return new EditorView(target, {
    state,
    nodeViews: trackedViews(nodeViews),
    attributes: { class: 'pm-editor', spellcheck: 'false', 'aria-label': 'Document' },
    // What comes from outside goes through the core (`reportPaste`), never
    // through here; this is for a table or picture dragged in the report.
    transformPastedHTML: () => '',
    transformPasted: withNewIds,
    // Dropped files never load in the page.
    handleDrop: (v, event, _slice, moved) => {
      if (event.dataTransfer && event.dataTransfer.files && event.dataTransfer.files.length) {
        event.preventDefault();
        toast('Use + Image to add pictures; dropped files are not read.');
        return true;
      }
      if (!v.dragging && event.dataTransfer) {
        // Text dragged in from another program: as a paste there.
        event.preventDefault();
        const to = v.posAtCoords({ left: event.clientX, top: event.clientY });
        const [html, text] = ['text/html', 'text/plain'].map((type) => event.dataTransfer.getData(type));
        if (!to || !(html || text)) return true;
        v.dispatch(v.state.tr.setSelection(TextSelection.near(v.state.doc.resolve(to.pos))));
        reportPaste.insert({ html, text }, 'match');
        return true;
      }
      // The words selected here, dragged (with Ctrl: copied).
      if (!v.dragging || !(v.state.selection instanceof TextSelection)) return false;
      const at = v.posAtCoords({ left: event.clientX, top: event.clientY });
      if (at) dropRunner(v, at.pos, !moved);
      event.preventDefault();
      return true;
    },
    // Until a paste is in, letters wait for it and other keys do nothing.
    handleKeyDown: (_v, event) => Boolean(pasteUnderWay) && event.key.length > 1,
    handleTextInput: (v, from, to, text) => {
      if (pasteUnderWay) {
        pasteUnderWay.typed += text;
        return true;
      }
      const before = v.state.doc.textBetween(Math.max(0, from - 1), from, '\n', '\n');
      if (text === '=' && (from === v.state.selection.$from.start() || /\s/.test(before))) {
        openValuePicker();
        return true;
      }
      if (text === '$' && before === '$') {
        v.dispatch(v.state.tr.delete(from - 1, from));
        editorCommands.inlineMath();
        return true;
      }
      return false;
    },
    handleClickOn: (v, pos, node, nodePos, event) => {
      const link = event.target.closest && event.target.closest('.safe-link');
      if (link) {
        showSafeLink(link, link.getAttribute('data-href'));
        return true;
      }
      return false;
    },
    // What is deleted is not copied along.
    transformCopied: withoutDeleted,
    dispatchTransaction(given) {
      const tr = withTracking(given);
      if (tr.docChanged || tr.selectionSet) typedAt = null;
      const state = view.state.apply(tr);
      view.updateState(state);
      if ((tr.docChanged || tr.getMeta('commands')) && !tr.getMeta('remote')) {
        sendChanges(state, tr.getMeta('label') || markLabel(tr), { more: tr.getMeta('commands'), coalesce: tr.getMeta('coalesce'), ask: tr.getMeta('ask') });
      }
      const id = blockIdAt(state);
      if (id !== lastBlockId) {
        lastBlockId = id;
        callInOrder('seal_step');
        renderOutlineActive();
      }
      emit('selection-changed');
    },
  });
}

// ---------------------------------------------------------------- layer A: format strip

function updateFormatStrip(v) {
  const b = currentBlock(v.state);
  const style = $('fmt-style');
  if (b) {
    const own = paragraphStyle(b.node.attrs.format, store.state?.styles) && `own:${b.node.attrs.format.style}`;
    if (own) style.value = own;
    else if (b.node.type === schema.nodes.heading) style.value = `h${b.node.attrs.level}`;
    else if (b.node.type === schema.nodes.paragraph) style.value = b.node.attrs.style;
    else style.value = 'normal';
    $('fmt-dir').textContent = { auto: '⇄ Auto', ltr: '⇄ LTR', rtl: '⇄ RTL' }[b.node.attrs.dir || 'auto'];
    $('fmt-lang').value = b.node.attrs.lang || '';
  }
  const align = b?.node.attrs.align && shownAlign(b.node.attrs, store.state?.styles);
  for (const btn of document.querySelectorAll('[data-align]')) btn.classList.toggle('btn-active', btn.dataset.align === align);
  const marks = v.state.storedMarks || v.state.selection.$from.marks();
  const look = shownMarks(lookOfMarks(marks), b?.node.attrs.format, store.state?.styles);
  for (const name of ['bold', 'italic', 'underline', 'strike']) {
    $(`fmt-${name}`).classList.toggle('btn-active', look[name] === true);
  }
  const script = marks.find((m) => m.type === schema.marks.script)?.attrs.value;
  $('fmt-superscript').classList.toggle('btn-active', script === 'super');
  $('fmt-subscript').classList.toggle('btn-active', script === 'sub');
}

// ---------------------------------------------------------------- layer B: bubble menu

function updateBubble(v) {
  const bubble = $('bubble-menu');
  const { from, to, empty } = v.state.selection;
  if (empty || !(v.state.selection instanceof TextSelection) || !v.hasFocus()) {
    show(bubble, false);
    return;
  }
  const start = v.coordsAtPos(from);
  const end = v.coordsAtPos(to);
  show(bubble, true);
  const left = Math.max(8, Math.min((start.left + end.left) / 2 - bubble.offsetWidth / 2, window.innerWidth - bubble.offsetWidth - 8));
  bubble.style.left = `${left}px`;
  bubble.style.top = `${Math.max(8, start.top - bubble.offsetHeight - 8)}px`;
}

// ---------------------------------------------------------------- layer C: empty-line "+"

function updateEmptyLine(v) {
  const plus = $('empty-line-plus');
  const { $from, empty } = v.state.selection;
  const inEmpty = empty && $from.parent.type === schema.nodes.paragraph && $from.parent.content.size === 0 && v.hasFocus();
  if (!inEmpty) {
    show(plus, false);
    return;
  }
  const c = v.coordsAtPos($from.pos);
  const paper = $('editor').getBoundingClientRect();
  show(plus, true);
  plus.style.left = `${paper.left - 34}px`;
  plus.style.top = `${c.top - 3}px`;
}

// ---------------------------------------------------------------- popovers

/** Colours of `kind` marks already in the report, most used first. */
function usedColors(kind) {
  const counts = new Map();
  view.state.doc.descendants((n) => {
    for (const m of n.marks || []) {
      if (m.type.name === kind && m.attrs.value) counts.set(m.attrs.value.toUpperCase(), (counts.get(m.attrs.value.toUpperCase()) || 0) + 1);
    }
  });
  return [...counts.entries()].sort((x, y) => y[1] - x[1]).map(([c]) => c);
}

function showColorPopover(anchor, kind) {
  const pop = $('popover-color');
  const { from } = view.state.selection;
  const mark = view.state.doc.resolve(from).marks().find((m) => m.type.name === kind);
  fill(
    pop,
    h('div', { class: 'panel-label' }, kind === 'highlight' ? 'Highlight colour' : 'Text colour'),
    colorPanel({
      current: mark ? mark.attrs.value : '',
      used: usedColors(kind),
      noneLabel: kind === 'highlight' ? 'No highlight' : 'Automatic',
      pick: (c) => {
        show(pop, false);
        format(() => applyMark(kind, c && COLOR_RE.test(c) ? { value: c } : null));
      },
    }),
  );
  placeNear(pop, anchor.getBoundingClientRect());
  hideOnOutsideClick(pop);
}

/** The window to change the note at `pos`. */
function editNote(pos) {
  editAtom(pos, openNote, 'Change note');
}

/** The window to change where the cross-reference at `pos` goes. */
function editCrossRef(pos) {
  editAtom(pos, ({ target }, change) => openCrossRef(reportBlocks(), target, change), 'Change cross-reference');
}

/** The blocks that are made by the app and hold nothing of the writer's. */
const MADE = ['contents', 'index', 'bibliography', 'page_break', 'column_break'];

/** On the pages, where such a block can't be selected: takes out the one
 * before the text the cursor is at the start of, or after its end. */
function removeMadeBeside(back) {
  const { doc, selection, tr } = view.state;
  const { $head } = selection;
  // In a list, the key is about its items.
  if (!selection.empty || $head.depth !== 2) return false;
  const edge = doc.resolve(back ? $head.before(2) : $head.after(2));
  const node = back ? edge.nodeBefore : edge.nodeAfter;
  if (!node || !MADE.includes(node.type.name)) return false;
  view.dispatch(back ? tr.delete(edge.pos - node.nodeSize, edge.pos) : tr.delete(edge.pos, edge.pos + node.nodeSize));
  return true;
}

/** The report's headings with their numbers, in order: `{ id, line }`. */
export const headingList = () => (view ? crossRefTargets(reportBlocks(), store.state?.type_look).filter((t) => t.kind === 'heading') : []);

/** Every block of the report, for the choice of a cross-reference. */
function reportBlocks() {
  const out = [];
  view.state.doc.forEach((section) => section.children.filter((b) => !isGone(b)).forEach((b) => out.push({ type: b.type.name, id: b.attrs.id, text: liveText(b), attrs: b.attrs })));
  return out;
}

/** The words round `$pos` that carry one link, or one mark of another
 * `type` (from, to), or null when it is not in or beside any. */
function linkRange($pos, type = schema.marks.link) {
  const isLinked = (n) => (n && n.isText ? type.isInSet(n.marks) : null);
  const mark = isLinked($pos.nodeAfter) || isLinked($pos.nodeBefore);
  if (!mark) return null;
  const at = $pos.parentOffset;
  let run = null;
  let found = null;
  $pos.parent.forEach((child, offset) => {
    if (found) return;
    const linked = child.isText && mark.isInSet(child.marks);
    if (linked) run = run ? { from: run.from, to: offset + child.nodeSize } : { from: offset, to: offset + child.nodeSize };
    else run = null;
    if (run && at >= run.from && at <= run.to) {
      const next = $pos.parent.childAfter(run.to).node;
      if (!next || !next.isText || !mark.isInSet(next.marks)) found = run;
    }
  });
  return found ? { from: $pos.start() + found.from, to: $pos.start() + found.to } : null;
}

/** Phase 10 part 5: a link round the cursor, or an inline equation, a
 * value, a note or a cross-reference right beside it, opens its own editor where the
 * caret is (on the pages when they are on show). `dx` is how far (points)
 * from the cursor the click was, right is +: a click on such a thing puts
 * the cursor at its near edge, a click on a letter within half a letter.
 * False, with nothing opened, when there is none there. */
export function openItemAtCursor(dx) {
  const sel = view.state.selection;
  if (!(sel instanceof TextSelection) || !sel.empty) return false;
  const $c = sel.$head;
  if (linkRange($c)) {
    editLink();
    return true;
  }
  if (Math.abs(dx) < ITEM_SLACK_PT) return false;
  const block = $c.depth >= 2 ? $c.node(2).attrs : {};
  const rtl = block.dir === 'rtl' || (block.dir === 'auto' && block.lang === 'ar');
  const side = dx > 0 !== rtl ? 1 : -1;
  const node = side > 0 ? $c.nodeAfter : $c.nodeBefore;
  const pos = node && side < 0 ? $c.pos - node.nodeSize : $c.pos;
  if (node && node.type === schema.nodes.math_inline) {
    openMath(cursorRect(), { inline: true, latex: node.attrs.latex, pos });
    return true;
  }
  if (node && node.type === schema.nodes.data_pill) {
    openValuePicker({ pos, reference: node.attrs.reference });
    return true;
  }
  if (node && node.type === schema.nodes.sparkline) {
    editSparkline(pos);
    return true;
  }
  if (node && node.type === schema.nodes.citation) {
    editCitation(pos);
    return true;
  }
  if (node && node.type === schema.nodes.footnote) {
    editNote(pos);
    return true;
  }
  if (node && node.type === schema.nodes.cross_ref) {
    editCrossRef(pos);
    return true;
  }
  return false;
}

/** A click this far (points) or more from the cursor it put down was on
 * something that is not a letter (half of a wide letter is less). */
const ITEM_SLACK_PT = 3;

/** A display equation's editor, for block `id` (a double-click on it on
 * the pages). False when the block is not an equation. */
export function openEquation(id, rect) {
  const pos = blockPosById(id);
  const node = pos >= 0 ? view.state.doc.nodeAt(pos) : null;
  if (!node || node.type !== schema.nodes.equation) return false;
  openMath(rect, { inline: false, latex: node.attrs.latex, pos });
  return true;
}

/** The window to change the citation at `pos`. */
function editCitation(pos) {
  editAtom(pos, openCitation, 'Change citation');
}

/** Opens `open(attrs, change)` for the inline or block at `pos`; `change`
 * sets the attributes it gives, if the node is still there, as an undo
 * step of its own named `label`. */
function editAtom(pos, open, label) {
  const type = view.state.doc.nodeAt(pos).type;
  open(view.state.doc.nodeAt(pos).attrs, (attrs) => {
    const node = view.state.doc.nodeAt(pos);
    if (node && node.type === type) view.dispatch(view.state.tr.setNodeMarkup(pos, null, { ...node.attrs, ...attrs }).setMeta('label', label));
  });
}

/** The window to change the sparkline at `pos`. */
function editSparkline(pos) {
  editAtom(pos, openSparkline, 'Change sparkline');
}

/** References > Mark for index: the selected words, or the marked ones round
 * the cursor. */
function markIndex() {
  const type = schema.marks.index_term;
  const { selection } = view.state;
  const { from, to } = (selection.empty && linkRange(selection.$head, type)) || selection;
  const words = view.state.doc.textBetween(from, to, ' ', ' ').trim();
  if (!words) {
    toast('Select the words to list in the index first.');
    return;
  }
  let now = null;
  view.state.doc.nodesBetween(from, to, (n) => {
    now ??= type.isInSet(n.marks)?.attrs ?? null;
  });
  openIndexTerm(words, now, (attrs, places) => {
    const { tr } = view.state;
    const spots = reportFind.spots(places).filter((s) => s && !s.whole);
    for (const s of [{ from, to }, ...spots]) {
      tr.removeMark(s.from, s.to, type);
      if (attrs) tr.addMark(s.from, s.to, type.create(attrs));
    }
    view.dispatch(tr.setMeta('label', attrs ? 'Mark for index' : 'Take out of index'));
    return 1 + spots.filter((s) => s.from >= to || s.to <= from).length;
  });
}

function editLink() {
  const range = view.state.selection.empty ? linkRange(view.state.selection.$head) : null;
  if (range) view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, range.from, range.to)));
  const { from, to, empty } = view.state.selection;
  if (empty) {
    toast('Select the words to link first.');
    return;
  }
  let current = '';
  view.state.doc.nodesBetween(from, to, (n) => {
    const m = n.marks && n.marks.find((x) => x.type === schema.marks.link);
    if (m) current = m.attrs.href;
  });
  promptText('Link (https:// or mailto:)', current, (value) => {
    if (!value) {
      view.dispatch(wordsMarked(view.state, 'link', null, { from, to }));
      return;
    }
    if (!isSafeLink(value) || value.startsWith('#')) {
      toast('Only https:// and mailto: links are allowed.', 'error');
      return;
    }
    view.dispatch(wordsMarked(view.state, 'link', { href: value }, { from, to }));
  });
}

function showSafeLink(anchor, href) {
  const pop = $('popover-safe-link');
  $('safe-link-url').textContent = href;
  $('safe-link-open').onclick = async () => {
    show(pop, false);
    const r = await call('open_link', { url: href });
    if (r.kind === 'error') toast(r.message, 'error');
  };
  placeNear(pop, anchor.getBoundingClientRect());
  hideOnOutsideClick(pop);
}

function showPillTooltip(anchor, ref) {
  const pop = $('pill-tooltip');
  const v = store.pills.get(ref);
  $('pt-ref').textContent = ref;
  $('pt-meta').textContent = v === null ? 'This reference does not resolve to one value. Fix it before export.' : `Current value: ${v ?? '…'}`;
  $('pt-open').onclick = () => {
    show(pop, false);
    const table = ref.includes('[') ? ref.slice(0, ref.indexOf('[')) : null;
    const sheet = ref.includes('!') ? ref.slice(0, ref.indexOf('!')).replace(/^'|'$/g, '') : null;
    emit('open-table', table || sheet);
  };
  placeNear(pop, anchor.getBoundingClientRect());
  hideOnOutsideClick(pop);
}

export function promptText(label, value, done) {
  const modal = $('modal-prompt');
  $('prompt-label').textContent = label;
  const input = $('prompt-input');
  input.value = value || '';
  show(modal, true);
  input.focus();
  input.select();
  const finish = (ok) => {
    show(modal, false);
    $('prompt-ok').onclick = null;
    input.onkeydown = null;
    if (ok) done(input.value.trim());
    if (view) view.focus();
  };
  $('prompt-ok').onclick = () => finish(true);
  $('prompt-cancel').onclick = () => finish(false);
  input.onkeydown = (e) => {
    if (e.key === 'Enter') finish(true);
    if (e.key === 'Escape') finish(false);
  };
}

/** Puts a live value at the cursor. */
export function insertLiveValue(reference) {
  store.pills.delete(reference);
  insertInline(schema.nodes.data_pill.create({ reference }));
  schedulePills(0);
}

// "=" value picker: choose a calc table cell or type a reference.
export async function openValuePicker(edit = null) {
  const pop = $('popover-value');
  const input = $('val-ref');
  const result = $('val-result');
  const list = $('val-picker-list');
  input.value = edit ? edit.reference : '';
  result.textContent = 'Type a reference such as Capital[Total] or Summary!C2, or pick a column.';
  placeNear(pop, view ? cursorRect() : { left: 200, right: 200, top: 200, bottom: 200 });
  input.focus();
  const ov = await call('calc_overview');
  if (ov.kind === 'calc_overview') {
    store.overview = ov;
    const settings = store.state.settings.map((s) => s.name);
    fill(
      list,
      columnList([...(settings.length ? [{ name: 'Settings', columns: settings }] : []), ...ov.tables], (reference) => {
        input.value = reference;
        check();
      }),
    );
  }
  let timer = 0;
  async function check() {
    const ref = input.value.trim();
    if (!ref) return null;
    const r = await call('resolve_pills', { references: [ref] });
    const v = r.kind === 'pills' ? r.values[0] : null;
    result.textContent = v === null ? 'This does not resolve to one value (a column needs a row, e.g. Capital[Total] on the totals row, or a cell like Summary!C2).' : `Value now: ${v}`;
    result.classList.toggle('error', v === null);
    return v;
  }
  input.oninput = () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(check, 250);
  };
  const insert = () => {
    const ref = input.value.trim();
    show(pop, false);
    if (!ref) return;
    store.pills.delete(ref);
    // Phase 10 part 5: an existing value (from the pages) changes its
    // reference in place.
    const node = edit ? view.state.doc.nodeAt(edit.pos) : null;
    if (node && node.type === schema.nodes.data_pill) view.dispatch(view.state.tr.setNodeMarkup(edit.pos, null, { reference: ref }));
    else if (!edit) insertLiveValue(ref);
    schedulePills(0);
  };
  $('val-insert').onclick = insert;
  input.onkeydown = (e) => {
    if (e.key === 'Enter') insert();
    if (e.key === 'Escape') {
      show(pop, false);
      if (!edit) insertInline(schema.text('='));
    }
  };
  hideOnOutsideClick(pop);
}

// "$$" / + Eq: an equation, written in its box (`equationbox.js`). `piece`:
// what a new one starts with.
function openMath(rect, { inline, latex, pos, piece }) {
  const done = (value) => {
    if (pos !== undefined) {
      const node = view.state.doc.nodeAt(pos);
      if (node) view.dispatch(view.state.tr.setNodeMarkup(pos, null, { ...node.attrs, latex: value }));
    } else if (inline) insertInline(schema.nodes.math_inline.create({ latex: value }));
    else insertBlockAfter(schema.nodes.equation.create({ latex: value }));
  };
  openEquationBox(rect, { inline, latex, piece, done });
}

// ---------------------------------------------------------------- moving blocks

/** Heading level of each block (0 if not a heading), per section. */
function sectionLevels(doc) {
  const out = [];
  doc.forEach((sec) => {
    const levels = [];
    sec.forEach((b) => levels.push(b.type === schema.nodes.heading ? b.attrs.level : 0));
    out.push(levels);
  });
  return out;
}

/** Section index and block index of a block, or null. */
function locateBlock(doc, id) {
  let found = null;
  doc.forEach((sec, _o, si) => {
    if (found) return;
    sec.forEach((b, _bo, i) => {
      if (!found && b.attrs.id === id) found = { si, i };
    });
  });
  return found;
}

/** Position of block `k` of section `si` (k may be the section's length). */
function blockPos(doc, si, k) {
  let pos = 0;
  for (let s = 0; s < si; s += 1) pos += doc.child(s).nodeSize;
  const sec = doc.child(si);
  pos += 1;
  for (let b = 0; b < k; b += 1) pos += sec.child(b).nodeSize;
  return pos;
}

function selectAt(tr, pos) {
  const node = tr.doc.nodeAt(pos);
  if (node && node.isTextblock) tr.setSelection(TextSelection.create(tr.doc, pos + 1 + 0));
  else if (node) tr.setSelection(NodeSelection.create(tr.doc, pos));
  return tr;
}

/** Moves blocks [start, end) of a section to `index` of another (index counted without them). */
function moveRun(from, to, label) {
  const { doc } = view.state;
  const a = blockPos(doc, from.section, from.start);
  const b = blockPos(doc, from.section, from.end);
  const content = doc.slice(a, b).content;
  const tr = view.state.tr.delete(a, b);
  const at = blockPos(tr.doc, to.section, to.index);
  tr.insert(at, content);
  selectAt(tr, at);
  tr.setMeta('label', label);
  view.dispatch(tr.scrollIntoView());
  const dom = view.nodeDOM(at);
  if (dom && dom.scrollIntoView) dom.scrollIntoView({ block: 'nearest' });
}

const moveLabel = (doc, from) => {
  const node = doc.child(from.section).child(from.start);
  return node.type === schema.nodes.heading && from.end - from.start > 1 ? 'Move heading and its content' : 'Move block';
};

export const blockMoves = {
  /** One step up (-1) or down (+1); a heading takes its content along. */
  step(id, dir) {
    const { doc } = view.state;
    const at = locateBlock(doc, id);
    if (!at) return false;
    const plan = planMove(sectionLevels(doc), at.si, at.i, dir);
    if (plan.error) {
      toast(plan.error);
      return false;
    }
    moveRun(plan.from, plan.to, moveLabel(doc, plan.from));
    return true;
  },
  /** Moves a block (with its heading run) before `beforeId`, or to the start of `sectionId`. */
  moveTo(id, { beforeId = null, sectionId = null } = {}) {
    const { doc } = view.state;
    const at = locateBlock(doc, id);
    if (!at) return false;
    const levels = sectionLevels(doc);
    const from = { section: at.si, start: at.i, end: runEnd(levels[at.si], at.i) };
    let to;
    if (beforeId) {
      const t = locateBlock(doc, beforeId);
      if (!t) return false;
      if (t.si === at.si && t.i >= from.start && t.i < from.end) return false;
      const index = t.si === at.si && t.i > from.start ? t.i - (from.end - from.start) : t.i;
      to = { section: t.si, index };
    } else {
      let si = -1;
      doc.forEach((sec, _o, k) => {
        if (sec.attrs.id === sectionId) si = k;
      });
      if (si < 0) return false;
      to = { section: si, index: 0 };
    }
    if (to.section !== from.section && from.start === 0 && from.end === levels[from.section].length) {
      toast('A section keeps at least one block. Move the section, or add a block to it first.');
      return false;
    }
    if (to.section === from.section && to.index === from.start) return false;
    moveRun(from, to, moveLabel(doc, from));
    return true;
  },
  duplicate(id) {
    const { doc } = view.state;
    const at = locateBlock(doc, id);
    if (!at) return false;
    const pos = blockPos(doc, at.si, at.i);
    const node = doc.nodeAt(pos);
    // The copy gets a new ID from the ID plugin.
    const tr = view.state.tr.insert(pos + node.nodeSize, node.copy(node.content));
    selectAt(tr, pos + node.nodeSize);
    tr.setMeta('label', 'Duplicate block');
    view.dispatch(tr.scrollIntoView());
    return true;
  },
  remove(id) {
    const { doc } = view.state;
    const at = locateBlock(doc, id);
    if (!at) return false;
    const pos = blockPos(doc, at.si, at.i);
    const node = doc.nodeAt(pos);
    const tr = view.state.tr;
    // A section keeps at least one block: its last one becomes an empty line.
    // On a free-layout page that line is in no frame.
    if (doc.child(at.si).childCount === 1) tr.replaceWith(pos, pos + node.nodeSize, doc.child(at.si).attrs.canvas ? emptyLines.make() : schema.nodes.paragraph.create());
    else tr.delete(pos, pos + node.nodeSize);
    tr.setMeta('label', 'Delete block');
    view.dispatch(tr);
    return true;
  },
  /** Puts the cursor in (or selects) a block and scrolls to it. */
  select(id) {
    const { doc } = view.state;
    const at = locateBlock(doc, id);
    if (!at) return false;
    const pos = blockPos(doc, at.si, at.i);
    view.dispatch(selectAt(view.state.tr, pos).scrollIntoView());
    const dom = view.nodeDOM(pos);
    if (dom && dom.scrollIntoView) dom.scrollIntoView({ block: 'center' });
    view.focus();
    return true;
  },
};

/** The document as the outline shows it. */
// ---------------------------------------------------------------- page columns

/** Same rule as Block::spans_columns in the AST. */
function spanRule(node) {
  const t = node.type.name;
  const a = node.attrs;
  if (t === 'column_break') return { fixed: true, byDefault: false, why: 'A column break always sits in a column.' };
  if (t === 'page_break') return { fixed: true, byDefault: true, why: 'A page break always spans the columns.' };
  if ((t === 'table_ref' && a.layout === 'auto_landscape') || (t === 'chart_ref' && a.width === 'auto_landscape')) {
    return { fixed: true, byDefault: true, why: 'Landscape blocks get their own page, so they always span.' };
  }
  const byDefault = (t === 'heading' && a.level <= 1) || t === 'table_ref' || (t === 'chart_ref' && a.width !== 'half');
  return { fixed: false, byDefault };
}

export function spansColumns(node) {
  const r = spanRule(node);
  if (r.fixed) return r.byDefault;
  return typeof node.attrs.span === 'boolean' ? node.attrs.span : r.byDefault;
}

// Marks each block in a section with page columns as spanning or flowing,
// so the editor lays it out like the PDF (CSS columns).
const columnsPlugin = new Plugin({
  key: new PluginKey('columns'),
  props: {
    decorations(state) {
      const decos = [];
      state.doc.forEach((sec, offset) => {
        if (!sec.attrs.columns) return;
        sec.forEach((b, o) => {
          const from = offset + 1 + o;
          const spans = spansColumns(b);
          decos.push(Decoration.node(from, from + b.nodeSize, { class: spans ? 'col-span' : 'col-flow', 'data-col': spans ? 'span' : 'flow' }));
        });
      });
      return DecorationSet.create(state.doc, decos);
    },
  },
});

// Page view part 2: a page gap before each block that starts a new page in
// the PDF, from the page map Rust lays out after each pause in typing.
const pagesKey = new PluginKey('pages');
const pagesPlugin = new Plugin({
  key: pagesKey,
  state: {
    init: () => 0,
    apply: (tr, v) => tr.getMeta(pagesKey) ?? v,
  },
  props: {
    decorations(state) {
      const map = currentPageMap();
      if (!map) return null;
      const decos = [];
      state.doc.forEach((sec, offset) => {
        const ids = [];
        const pos = new Map();
        sec.forEach((b, o) => {
          if (!b.attrs.id) return;
          ids.push(b.attrs.id);
          pos.set(b.attrs.id, offset + 1 + o);
        });
        const pages = sectionBreaks(map, sec.attrs.id, ids);
        if (!pages) return;
        for (const brk of pages.breaks) {
          decos.push(
            Decoration.widget(pos.get(brk.id), () => pageGap(sec, brk), {
              side: -1,
              key: `gap-${brk.id}-${brk.page}-${pagesKey.getState(state)}`,
              ignoreSelection: true,
            }),
          );
        }
      });
      return DecorationSet.create(state.doc, decos);
    },
  },
  view: () => ({ update: () => schedulePageLayout() }),
});

const PAGE_MAP_PAUSE_MS = 700;
let pageMapTimer = null;
let pageMapSeq = 0;
let pageMapBusy = false;

/** Asks Rust where the PDF breaks the pages, after a pause in editing. */
function refreshPageMap() {
  clearTimeout(pageMapTimer);
  pageMapTimer = setTimeout(async () => {
    if (pageMapBusy) {
      refreshPageMap();
      return;
    }
    pageMapBusy = true;
    const seq = ++pageMapSeq;
    let r = null;
    try {
      r = await call('page_map');
    } catch {
      r = null;
    }
    pageMapBusy = false;
    // A newer request is coming: this answer is out of date.
    if (seq !== pageMapSeq || !r || r.kind !== 'page_map' || !view) return;
    setPageMap(r);
    emit('page-count', r.numbers.length);
    view.dispatch(view.state.tr.setMeta(pagesKey, seq).setMeta('addToHistory', false));
  }, PAGE_MAP_PAUSE_MS);
}

export function outlineData() {
  if (!view) return [];
  const masters = (store.state && store.state.master_pages) || [];
  const out = [];
  view.state.doc.forEach((sec, _o, index) => {
    const master = masters.find(([k]) => k === sec.attrs.master_page);
    const blocks = [];
    // A block that was taken out is no longer part of the report.
    sec.children.filter((b) => !isGone(b)).forEach((b) => blocks.push({ id: b.attrs.id, ...describeBlock(b) }));
    out.push({ id: sec.attrs.id, title: sec.attrs.title || `Section ${index + 1}`, master: master ? master[1] : sec.attrs.master_page, blocks });
  });
  return out;
}

const captionOf = (a) => captionText(a.caption).trim();

function describeBlock(b) {
  const a = b.attrs;
  switch (b.type.name) {
    case 'heading':
      return { kind: 'heading', level: a.level, label: shortText(liveText(b)) || '(empty heading)' };
    case 'paragraph':
      return { kind: 'paragraph', level: 0, label: shortText(liveText(b)) || '(empty line)' };
    case 'list':
      return { kind: 'list', level: 0, label: `List: ${shortText(liveText(b), 34) || 'empty'}` };
    case 'table_ref':
      return { kind: 'table', level: 0, label: `Table: ${a.table}` };
    case 'chart_ref':
      return { kind: 'chart', level: 0, label: `Chart: ${shortText(captionOf(a), 33) || chartName(a.chart)}` };
    case 'equation':
      return { kind: 'equation', level: 0, label: `Equation: ${shortText(a.latex, 30)}` };
    case 'image':
      return { kind: 'image', level: 0, label: `Image: ${shortText(a.alt, 33) || 'no alt text'}` };
    case 'page_break':
      return { kind: 'break', level: 0, label: 'Page break' };
    case 'column_break':
      return { kind: 'break', level: 0, label: 'Column break' };
    default:
      return { kind: 'other', level: 0, label: b.type.name };
  }
}

function chartName(id) {
  const c = store.chartNames && store.chartNames.get(id);
  return c || id;
}

// ---------------------------------------------------------------- outline & sections

function renderOutline() {
  if (!view) return;
  const masters = (store.state && store.state.master_pages) || [];
  const select = $('select-master-page');
  fill(select, masters.map(([k, l]) => h('option', { value: k }, l)));
  // The tree itself is drawn by outline.js (debounced, only while shown).
  emit('outline-changed');
  renderOutlineActive();
}

function currentSection() {
  if (!view) return null;
  const $from = view.state.selection.$from;
  if ($from.depth < 1) return { node: view.state.doc.firstChild, pos: 0 };
  return { node: $from.node(1), pos: $from.before(1) };
}

/** The section the cursor is in: `{ id, master_page, title, columns }`. */
export function sectionHere() {
  return currentSection()?.node.attrs || null;
}

function renderOutlineActive() {
  const sec = currentSection();
  if (!sec) return;
  emit('outline-active', { section: sec.node.attrs.id, block: blockIdAt(view.state) || currentBlock(view.state)?.node.attrs.id || null });
  $('select-master-page').value = sec.node.attrs.master_page;
  $('section-title').value = sec.node.attrs.title || '';
}

function updateSection(attrs) {
  const sec = currentSection();
  if (!sec) return;
  view.dispatch(view.state.tr.setNodeMarkup(sec.pos, null, { ...sec.node.attrs, ...attrs }));
  renderOutline();
}

const COL_GAP_DEFAULT = 6;

function setSectionColumns(count, gapMm, line = false) {
  if (currentSection()?.node.attrs.canvas) {
    toast('A free-layout page has no text columns: put two text frames side by side.');
    return;
  }
  const n = Number(count);
  if (n === 1) {
    updateSection({ columns: null });
    return;
  }
  if (!(n >= 2 && n <= 4)) return;
  const gap = Math.round(Number(gapMm));
  const gap_mm = gap >= 4 && gap <= 20 ? gap : COL_GAP_DEFAULT;
  updateSection({ columns: line ? { count: n, gap_mm, line: true } : { count: n, gap_mm } });
}

function openColumnsMenu(anchor) {
  const sec = currentSection();
  if (!sec) return;
  const pop = $('popover-columns');
  const cur = sec.node.attrs.columns;
  const gap = h('input', {
    id: 'columns-gap',
    type: 'number',
    min: '4',
    max: '20',
    step: '1',
    value: String(cur ? cur.gap_mm : COL_GAP_DEFAULT),
    'aria-label': 'Gap between columns in millimetres',
  });
  const pick = (n) =>
    h(
      'button',
      {
        type: 'button',
        class: `columns-pick${(cur ? cur.count : 1) === n ? ' picked' : ''}`,
        'data-columns': String(n),
        'aria-pressed': String((cur ? cur.count : 1) === n),
        onclick: () => {
          show(pop, false);
          setSectionColumns(n, gap.value, line.checked);
          view.focus();
        },
      },
      h('span', { class: 'columns-icon', 'aria-hidden': 'true' }, Array.from({ length: n }, () => h('i'))),
      n === 1 ? 'One' : `${n} columns`,
    );
  const line = h('input', { id: 'columns-line', type: 'checkbox', checked: !!(cur && cur.line) });
  const keep = () => {
    const now = currentSection();
    if (now && now.node.attrs.columns) setSectionColumns(now.node.attrs.columns.count, gap.value, line.checked);
  };
  gap.addEventListener('change', keep);
  line.addEventListener('change', keep);
  fill(
    pop,
    h('div', { class: 'picker-title' }, 'Page columns for this section'),
    h('div', { class: 'columns-row' }, [1, 2, 3, 4].map(pick)),
    h('label', { class: 'columns-gap' }, 'Gap ', gap, ' mm (4 to 20)'),
    h('label', { class: 'check-row columns-line' }, line, 'Line between columns'),
    h('div', { class: 'columns-note' }, 'Heading 1, tables and full-width charts span the columns. Change one with Span columns.'),
  );
  placeNear(pop, (anchor || $('editor')).getBoundingClientRect());
  hideOnOutsideClick(pop);
}

function addSection() {
  const sec = currentSection();
  const pos = sec ? sec.pos + sec.node.nodeSize : view.state.doc.content.size;
  const node = schema.nodes.section.create({ id: newSectionId(), master_page: 'report-body' }, [schema.nodes.paragraph.create({ id: newBlockId() })]);
  const tr = view.state.tr.insert(pos, node);
  tr.setSelection(TextSelection.near(tr.doc.resolve(pos + 2)));
  view.dispatch(tr.scrollIntoView());
  renderOutline();
  view.focus();
}

on('state', () => {
  renderOutline();
  repaintSheets();
  refreshPageMap();
});

// ---------------------------------------------------------------- wiring

export function initEditor() {
  const strip = [
    ['fmt-bold', 'bold'],
    ['fmt-italic', 'italic'],
    ['fmt-underline', 'underline'],
    ['fmt-strike', 'strike'],
    ['fmt-superscript', 'superscript'],
    ['fmt-subscript', 'subscript'],
    ['fmt-clear', 'clear'],
    ['fmt-dir', 'dir'],
    ['fmt-link', 'link'],
    ['ins-value', 'value'],
    ['ins-eq', 'equation'],
    ['ins-image', 'image'],
    ['ins-break', 'pageBreak'],
    ['ins-section', 'section'],
  ];
  // Formatting acts on the page selection when the pages show; the rest
  // (insert, link) on this editor's cursor.
  const formatting = new Set(['bold', 'italic', 'underline', 'strike', 'superscript', 'subscript', 'clear', 'dir']);
  for (const [id, cmd] of strip) {
    $(id).addEventListener('mousedown', (e) => e.preventDefault());
    $(id).addEventListener('click', () => (formatting.has(cmd) ? format(() => editorCommands[cmd]()) : editorCommands[cmd]()));
  }
  for (const btn of document.querySelectorAll('[data-align]')) {
    btn.addEventListener('mousedown', (e) => e.preventDefault());
    btn.addEventListener('click', () => format(() => editorCommands.align(btn.dataset.align)));
  }
  for (const btn of document.querySelectorAll('[data-list]')) {
    btn.addEventListener('mousedown', (e) => e.preventDefault());
    btn.addEventListener('click', () => format(() => editorCommands.list(btn.dataset.list === 'ordered')));
  }
  $('fmt-style').addEventListener('change', (e) => {
    const v = e.target.value;
    // The report's own styles are `ownstyles.js`'s.
    if (!v.includes(':')) format(() => editorCommands.style(v));
  });
  $('fmt-font').addEventListener('change', (e) => {
    const v = e.target.value;
    format(() => editorCommands.font(v));
  });
  $('fmt-size').addEventListener('change', (e) => {
    const v = e.target.value;
    format(() => editorCommands.size(v));
  });
  $('fmt-lang').addEventListener('change', (e) => {
    const v = e.target.value;
    format(() => editorCommands.lang(v));
  });
  $('fmt-color').addEventListener('click', (e) => showColorPopover(e.currentTarget, 'color'));
  $('fmt-highlight').addEventListener('click', (e) => showColorPopover(e.currentTarget, 'highlight'));
  $('fmt-outline').addEventListener('click', () => $('doc-outline').classList.toggle('hidden'));
  $('ins-table').addEventListener('click', (e) => openTablePicker(e.currentTarget));
  $('ins-chart').addEventListener('click', () => emit('new-chart'));
  $('ins-new-table').addEventListener('click', () => emit('new-doc-table'));

  for (const btn of document.querySelectorAll('#bubble-menu [data-cmd]')) {
    btn.addEventListener('mousedown', (e) => e.preventDefault());
    btn.addEventListener('click', (e) => {
      const cmd = btn.dataset.cmd;
      if (cmd === 'color' || cmd === 'highlight') showColorPopover(e.currentTarget, cmd);
      else editorCommands[cmd]();
    });
  }
  const plus = $('empty-line-plus');
  plus.addEventListener('mousedown', (e) => e.preventDefault());
  plus.addEventListener('click', () => {
    const menu = $('popover-empty-line');
    placeNear(menu, plus.getBoundingClientRect());
    hideOnOutsideClick(menu);
  });
  for (const btn of document.querySelectorAll('#popover-empty-line [data-insert]')) {
    btn.addEventListener('mousedown', (e) => e.preventDefault());
    btn.addEventListener('click', (e) => {
      show($('popover-empty-line'), false);
      const what = btn.dataset.insert;
      if (what === 'table') openTablePicker(e.currentTarget);
      else if (what === 'chart') emit('new-chart');
      else if (what === 'h1' || what === 'h2') editorCommands.style(what);
      else if (what === 'bullet') editorCommands.list(false);
      else editorCommands[what]();
    });
  }
  // The browser sets the selection after the button is let go.
  $('editor').addEventListener('mouseup', () => window.setTimeout(() => emit('mouse-selected'), 0));
  $('paper-title').addEventListener('change', (e) => {
    const title = e.target.value.trim() || 'Untitled report';
    callInOrder('edit', { label: 'Rename', commands: [{ op: 'set_title', title }] }).then((r) => {
      if (r.kind === 'error') toast(r.message, 'error');
      else absorb(r);
    });
  });
  $('select-master-page').addEventListener('change', (e) => updateSection({ master_page: e.target.value }));
  $('section-title').addEventListener('change', (e) => updateSection({ title: e.target.value.trim() || null }));
  $('btn-add-section').addEventListener('click', addSection);

  window.addEventListener('scroll', () => show($('bubble-menu'), false), true);
}

async function openTablePicker(anchor) {
  const ov = await call('calc_overview');
  if (ov.kind !== 'calc_overview') return;
  const pop = $('popover-empty-line');
  const menu = $('popover-table-list');
  fill(
    menu,
    h(
      'button',
      {
        class: 'picker-item',
        type: 'button',
        onclick: () => {
          show($('popover-tables'), false);
          emit('new-doc-table');
        },
      },
      '+ New table…',
    ),
    ov.tables.map((t) =>
      h(
        'button',
        {
          class: 'picker-item',
          type: 'button',
          onclick: () => {
            show($('popover-tables'), false);
            editorCommands.table(t.name);
          },
        },
        `${t.name} (${t.rows} rows)`,
      ),
    ),
  );
  show(pop, false);
  placeNear($('popover-tables'), anchor.getBoundingClientRect());
  hideOnOutsideClick($('popover-tables'));
}

/** Where the block with this ID starts in the editor's document; -1 if it
 * is not there. */
function blockPosById(id) {
  let found = -1;
  view.state.doc.descendants((node, pos) => {
    if (found >= 0) return false;
    if (node.attrs && node.attrs.id === id && node.type !== schema.nodes.section) {
      found = pos;
      return false;
    }
    return true;
  });
  return found;
}

/** Whether nothing is written yet: the report is one empty paragraph. */
export function documentIsBlank() {
  if (!view) return true;
  const { doc } = view.state;
  const block = doc.childCount === 1 && doc.firstChild.childCount === 1 && doc.firstChild.firstChild;
  return Boolean(block) && block.type === schema.nodes.paragraph && block.content.size === 0;
}

export function editorView() {
  return view;
}

export function focusEditor() {
  if (view) view.focus();
}

export { nodesToInlines };
