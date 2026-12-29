// The ribbon's Table, Picture and Chart tabs (Phase 13): each shows while
// one is selected on the pages (a table: the caret in a cell) or in the
// classic editor. Their commands are those of the cell's right-click menu,
// of the frame round a picture and of the classic editor's strip over each.
//
// The classic editor selects a table whole, with no cell, so there the
// buttons for rows, columns and merging are off.
import { call } from './ipc.js';
import { $, h, toast } from './dom.js';
import { on, emit } from './store.js';
import { blockMoves, editorCommands, pageText, TABLE_LAYOUTS, TABLE_LINES } from './editor.js';
import { editorMode, focusDocument, pagesBlock } from './pageedit.js';
import { cellChanges, PLACES } from './pagemath.js';
import { dialog } from './calc.js';
import { frames } from './canvasedit.js';
import { initPictureEdit, pictureGroups, showPicture } from './pictureedit.js';
import { showSidebar, sidebarHere } from './sidebartab.js';

/** How long the selection rests before the tabs follow it, so typing and
 * dragging never wait for them. */
const REST_MS = 120;

const onPages = () => editorMode() === 'pages';
const selected = () => (onPages() ? pagesBlock.selected() : editorCommands.selectedBlock());

/** Runs `change` on the report, on the pages after the keys before it. */
function changeReport(change) {
  if (onPages()) pagesBlock.change(change);
  else change();
}

// ---------------------------------------------------------------- commands

/** A command on the selected block: `run(block)`. */
const withBlock = (run) => () => {
  const now = selected();
  if (now) run(now.block);
};

const setFigure = (change) => withBlock((block) => changeReport(() => {
  editorCommands.figure(block, change);
}));

/** Lets the text after the selected picture or chart go around it, or not. */
const toggleWrap = () => {
  const now = selected();
  if (!now) return;
  const { wrap } = editorCommands.figure(now.block);
  changeReport(() => {
    editorCommands.figure(now.block, { wrap: !wrap }, now.shown);
  });
};

const setLook = (change) => withBlock((block) => {
  if (onPages()) pagesBlock.tableLook(change);
  else editorCommands.tableLook(block, change);
});

const remove = withBlock((block) => {
  if (onPages()) pagesBlock.remove(block);
  else blockMoves.remove(block);
});

/** Asks for one line of text about `block` and puts it in with `put`. */
function askText(title, intro, label, value, put) {
  dialog(title, intro, [{ id: 'text', label, value }], 'OK', async ({ text }) => {
    if (text !== value) changeReport(() => put(text));
    focusDocument();
    return true;
  });
}

const editCaption = (what) => withBlock((block) => {
  const was = pageText.caption(block);
  if (was === null) {
    toast('This caption has live values or formatting in it. Click in it on the pages to change it.');
    return;
  }
  askText('Caption', `Printed with the ${what}. Leave it empty for no caption.`, 'Caption', was, (text) => pageText.setCaption(block, text, 'Caption'));
});

const editAltText = withBlock((block) => {
  askText('Alt text', 'A short description of what the picture shows. Screen readers read it aloud to people who can’t see it.', 'Alt text', editorCommands.altText(block), (text) => {
    editorCommands.altText(block, text);
  });
});

const openTable = withBlock((block) => emit('open-table', { name: editorCommands.sourceOf(block), back: block }));
const openChart = withBlock((block) => emit('edit-chart', editorCommands.sourceOf(block)));

// ---------------------------------------------------------------- the tabs

/** Names in this list are `cellChanges`'s. */
const CELL_BUTTONS = [
  { name: 'row_above', label: 'Row above', icon: '⤒', tip: 'Insert a row above this one' },
  { name: 'row_below', label: 'Row below', icon: '⤓', tip: 'Insert a row below this one' },
  { name: 'column_left', label: 'Column left', icon: '⇤', tip: 'Insert a column left of this one' },
  { name: 'column_right', label: 'Column right', icon: '⇥', tip: 'Insert a column right of this one' },
  { name: 'delete_row', label: 'Delete row', icon: '⊖', tip: 'Delete this row' },
  { name: 'delete_column', label: 'Delete column', icon: '⊘', tip: 'Delete this column' },
  { name: 'merge_right', label: 'Merge right', icon: '⇹', tip: 'Merge with the cell on the right. The merged cell keeps the text of the first.' },
  { name: 'merge_below', label: 'Merge below', icon: '⇕', tip: 'Merge with the cell below. The merged cell keeps the text of the first.' },
  { name: 'unmerge', label: 'Unmerge', icon: '⊞', tip: 'Make this merged cell single cells again' },
].map((b) => ({ ...b, id: `table-${b.name}`, run: () => pagesBlock.changeCell(b.name) }));

/** Buttons for a choice of one: `values` are `[value, long name]`, `faces`
 * the label and icon of each value. */
const choices = (id, key, values, faces, set) =>
  values.map(([value, tip]) => ({ id: `${id}-${key}-${value}`, label: faces[value][0], icon: faces[value][1], tip, run: set({ [key]: value }) }));

const WRAP_TIP = 'The text after it goes around it, down to its foot. A table, picture, chart or equation starts below it.';

const placeGroup = (id, what) => ({
  name: 'Place',
  pri: 2,
  items: [...choices(id, 'place', PLACES.map(([value, name]) => [value, `${what} at the ${name.toLowerCase()} of the column`]), { left: ['Left', '⇤'], center: ['Centre', '↔'], right: ['Right', '⇥'] }, setFigure), { id: `${id}-wrap`, label: 'Wrap text', icon: '▤', also: 'around beside square', tip: WRAP_TIP, run: toggleWrap }],
});

const CHART_WIDTHS = [
  ['full_margin', 'As wide as the column'],
  ['half', 'Half as wide as the column'],
  ['auto_landscape', 'On a landscape page of its own'],
];

/** The tabs, for the Document panel in `ribbon.js`. */
export const blockTabs = [
  {
    id: 'table',
    label: 'Table',
    key: 'T',
    context: 'table',
    groups: [
      { name: 'Rows and columns', pri: 4, items: CELL_BUTTONS.slice(0, 6) },
      { name: 'Merge', pri: 3, items: CELL_BUTTONS.slice(6) },
      {
        name: 'Fit on the page',
        pri: 2,
        items: choices('table', 'layout', TABLE_LAYOUTS, { fit_margin: ['Fit to margins', '↔'], auto_landscape: ['Landscape', '▭'], repeat_header: ['Repeat header', '⬒'] }, setLook),
      },
      {
        name: 'Lines',
        pri: 2,
        items: choices('table', 'lines', TABLE_LINES, { all: ['All', '▦'], rows: ['Between rows', '☰'], header: ['Header and end', '═'], none: ['None', '□'] }, setLook),
      },
      {
        name: 'Table',
        pri: 3,
        items: [
          { label: 'Open in Calc', icon: '→', tip: 'Edit this table in Tables & Calc: formulas, formats, borders and column names', run: openTable },
          { label: 'Caption', icon: '✎', tip: 'Write or change the caption', run: editCaption('table') },
          { label: 'Remove', icon: '✕', tip: 'Take the table out of the report. It stays in Tables & Calc.', run: remove },
        ],
      },
    ],
  },
  {
    id: 'picture',
    label: 'Picture',
    key: 'J',
    context: 'image',
    groups: [
      placeGroup('picture', 'Picture'),
      { name: 'Size', pri: 4, rows: [['picture-width-box'], ['picture-own-width']] },
      ...pictureGroups,
      {
        name: 'Picture',
        pri: 3,
        items: [
          { label: 'Alt text', icon: 'ⓘ', tip: 'Describe the picture for people who can’t see it', run: editAltText },
          { label: 'Caption', icon: '✎', tip: 'Write or change the caption', run: editCaption('picture') },
          { label: 'Remove', icon: '✕', tip: 'Take the picture out of the report (Delete)', run: remove },
        ],
      },
    ],
  },
  {
    id: 'chart',
    label: 'Chart',
    key: 'C',
    context: 'chart',
    groups: [
      placeGroup('chart', 'Chart'),
      { name: 'Width', pri: 2, items: choices('chart', 'width', CHART_WIDTHS, { full_margin: ['Full', '▬'], half: ['Half', '▪'], auto_landscape: ['Landscape', '▭'] }, setFigure) },
      {
        name: 'Chart',
        pri: 3,
        items: [
          { label: 'Edit chart', icon: '▥', tip: 'Change the chart: its data, kind, titles and colours', run: openChart },
          { label: 'Caption', icon: '✎', tip: 'Write or change the caption', run: editCaption('chart') },
          { label: 'Remove', icon: '✕', tip: 'Take the chart out of the report (Delete). It stays in Charts.', run: remove },
        ],
      },
    ],
  },
];

// ---------------------------------------------------------------- following the selection

/** `turn`: counts the looks at the selection, so a late answer is dropped. */
const tabs = { timer: 0, turn: 0 };

function later() {
  window.clearTimeout(tabs.timer);
  tabs.timer = window.setTimeout(follow, REST_MS);
}

/** Marks the button of the value set now, in each group of `choices`. */
function press(id, look) {
  for (const [key, value] of Object.entries(look || {})) {
    for (const el of document.querySelectorAll(`[id^="${id}-${key}-"]`)) {
      const now = el.id === `${id}-${key}-${value}`;
      el.classList.toggle('btn-active', now);
      el.setAttribute('aria-pressed', String(now));
    }
  }
}

/** Shows whether text goes around the picture or chart, or can't here. */
function showWrap(id, { wrap, canWrap }) {
  const el = $(`${id}-wrap`);
  el.classList.toggle('btn-active', wrap);
  el.setAttribute('aria-pressed', String(wrap));
  el.disabled = !canWrap;
  el.title = canWrap ? WRAP_TIP : 'Text goes around pictures only on ordinary pages with one column';
}

/** Turns on the buttons for the changes the cell can take. */
function allowCell(cell, info) {
  const can = info ? cellChanges(cell, info) : [];
  const why = !cell
    ? 'Click a cell on the pages first (View › Pages)'
    : info && info.source
      ? `Filled by the pipeline ${info.source}: its rows and columns come from there`
      : null;
  for (const b of CELL_BUTTONS) {
    const el = $(b.id);
    el.disabled = !can.includes(b.name);
    el.title = why || b.tip;
  }
}

/** Puts a picture's width in its box: percent of the column, or null for
 * its own size. */
function showWidth(width) {
  $('picture-width').value = width ?? '';
}

/** Shows the tab for what is selected, with its settings. */
async function follow() {
  if (onPages() && pagesBlock.moving()) {
    later();
    return;
  }
  const turn = (tabs.turn += 1);
  const now = selected();
  if (now && now.kind === 'table') {
    const { cell } = now;
    const info = cell && (await call('live_cell', { block: cell.block, row: cell.row, col: cell.col }));
    if (turn !== tabs.turn) return;
    allowCell(cell, info && info.kind === 'live_cell' ? info : null);
    press('table', editorCommands.tableLook(now.block));
  } else if (now) {
    const figure = editorCommands.figure(now.block);
    const { place, width } = figure;
    const tab = now.kind === 'chart' ? 'chart' : 'picture';
    press(tab, { place, width });
    showWrap(tab, figure);
    if (now.kind === 'image' && document.activeElement !== $('picture-width')) showWidth(width);
    $('picture-own-width').disabled = width === null;
    if (now.kind === 'image') showPicture(now.block);
  }
  const sidebar = sidebarHere();
  showSidebar(sidebar?.box);
  // A picture alone in a frame has the Frame tab beside its own.
  emit('context-tab', [now?.kind, sidebar && 'sidebar', frames.now() && 'frame'].filter(Boolean));
}

function initWidth() {
  const box = $('picture-width');
  box.addEventListener('change', () => {
    const width = Math.round(Number(box.value));
    if (box.value && width >= 10 && width <= 100) setFigure({ width })();
    else toast('A picture is 10 to 100% of the column wide.');
    later();
  });
  box.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') showWidth(editorCommands.figure(selected()?.block)?.width);
    if (e.key === 'Enter' || e.key === 'Escape') focusDocument();
  });
  $('picture-own-width').title = 'Show the picture at its own size, no wider than the column';
  $('picture-own-width').addEventListener('mousedown', (e) => e.preventDefault());
  $('picture-own-width').addEventListener('click', setFigure({ width: null }));
}

export function initBlockTabs() {
  initWidth();
  initPictureEdit();
  for (const event of ['selection-changed', 'document-changed', 'document-loaded', 'editor-mode', 'final-text', 'frame-changed']) on(event, later);
}
