// The ribbon's Sidebar tab (Phase 14), there while the cursor is in a sidebar,
// pull quote or key figure: its side, size and look; and the Insert tab's
// buttons for a new one. The document's side is `sidebardoc.js`.
import { $, toast } from './dom.js';
import { on, store } from './store.js';
import { editorCommands } from './editor.js';
import { editorMode, focusDocument, pagesBlock } from './pageedit.js';
import { pickColor } from './frametab.js';
import { INSET, LINE, TEXTS, WIDTH } from './sidebarmodel.js';
import { fromMm, limitsText, toMm, unitName } from './unitsmodel.js';
import { windowUnit } from './units.js';

const onPages = () => editorMode() === 'pages';

/** The block with the cursor in a box, and the box: `{ block, box }`, or
 * null. */
export function sidebarHere() {
  const block = onPages() ? pagesBlock.caret() : editorCommands.caretBlock();
  const box = block && editorCommands.sidebar.of(block);
  return box ? { block, box } : null;
}

/** Runs `change(block)` on the report, on the pages after the keys before
 * it. */
function changeReport(change) {
  const now = sidebarHere();
  if (!now) return;
  if (onPages()) pagesBlock.change(() => change(now.block));
  else change(now.block);
  focusDocument();
}

const set = (change, label) => changeReport((block) => editorCommands.sidebar.change(block, change, label));

// ---------------------------------------------------------------- the tab

const choice = (key, value, label, icon, tip) => ({
  id: `sidebar-${key}-${value}`,
  label,
  icon,
  tip,
  run: () => set({ [key]: value }, key === 'side' ? 'Move sidebar' : 'Sidebar text'),
});

const TEXT_ICONS = { normal: '¶', quote: '❝', key_figure: '#' };

/** The tab, for the Document panel in `ribbon.js`. */
export const sidebarTab = {
  id: 'sidebar',
  label: 'Sidebar',
  key: 'B',
  context: 'sidebar',
  groups: [
    { name: 'Side', pri: 4, items: [choice('side', 'left', 'Left', '⇤', 'At the left of the text'), choice('side', 'right', 'Right', '⇥', 'At the right of the text')] },
    { name: 'Text', pri: 5, items: TEXTS.map(([value, name, tip]) => choice('text', value, name, TEXT_ICONS[value], tip)) },
    { name: 'Size', pri: 3, rows: [['sidebar-width-box'], ['sidebar-inset-box']] },
    { name: 'Look', pri: 3, rows: [['sidebar-fill', 'sidebar-line'], ['sidebar-line-width-box']] },
    {
      name: 'Sidebar',
      pri: 2,
      items: [
        { label: 'Into the text', icon: '⇲', tip: 'Take the box away and keep its text as paragraphs of the report', run: () => changeReport(editorCommands.sidebar.release) },
        { label: 'Delete', icon: '✕', tip: 'Take the box out with its text', run: () => changeReport(editorCommands.sidebar.remove) },
      ],
    },
  ],
};

/** The Insert tab's buttons. */
export const sidebarInserts = [
  ['sidebar', 'Sidebar', '◨', 'box aside text beside', 'A box of text beside this paragraph; the rest of the text goes around it'],
  ['quote', 'Pull quote', '❝', 'quotation callout large', 'A quote in large type beside this paragraph. Select words first to put them in it.'],
  ['key_figure', 'Key figure', '#', 'number statistic big large', 'A figure in very large type beside this paragraph, with room below to say what it is'],
].map(([kind, label, icon, also, tip]) => ({ label, icon, also, tip, run: () => editorCommands.sidebar.insert(kind, store.state?.type_look?.heading_color), keepFocus: true }));

// ---------------------------------------------------------------- the boxes to type in

const FIELDS = { width: WIDTH, inset: INSET };

/** Shows the look of the box with the cursor; nothing when there is none. */
export function showSidebar(box) {
  if (!box) return;
  const unit = windowUnit();
  for (const name of Object.keys(FIELDS)) {
    const input = $(`sidebar-${name}`);
    if (document.activeElement !== input) input.value = fromMm((box[name] ?? 0) / 10, unit);
  }
  for (const el of document.querySelectorAll('.sidebar-unit')) el.textContent = unitName(unit);
  const line = $('sidebar-line-width');
  if (document.activeElement !== line) line.value = box.line ? String(box.line.width / 10) : '';
  $('sidebar-fill').style.borderBottomColor = box.fill || 'transparent';
  $('sidebar-line').style.borderBottomColor = box.line?.color || 'transparent';
  for (const [key, now] of [['side', box.side], ['text', box.text ?? 'normal']]) {
    for (const el of document.querySelectorAll(`[id^="sidebar-${key}-"]`)) {
      const active = el.id === `sidebar-${key}-${now}`;
      el.classList.toggle('btn-active', active);
      el.setAttribute('aria-pressed', String(active));
    }
  }
}

/** A length typed in the box for `name`. */
function takeField(name) {
  const unit = windowUnit();
  const typed = $(`sidebar-${name}`).value;
  const tenths = Math.round(toMm(Number(typed), unit) * 10);
  const [low, high] = FIELDS[name];
  if (typed === '' || !(tenths >= low && tenths <= high)) {
    toast(`Type a length of ${limitsText(low / 10, high / 10, unit)}.`);
    showSidebar(sidebarHere()?.box);
    return;
  }
  set({ [name]: tenths }, name === 'width' ? 'Sidebar width' : 'Sidebar inset');
}

function takeLineWidth() {
  const tenths = Math.round(Number($('sidebar-line-width').value) * 10);
  const now = sidebarHere();
  if (!now) return;
  if (!(tenths >= LINE[0] && tenths <= LINE[1])) {
    toast(`A sidebar’s line is up to ${LINE[1] / 10} mm thick.`);
    showSidebar(now.box);
    return;
  }
  set({ line: tenths ? { color: now.box.line?.color ?? '#1F4E79', width: tenths } : null }, 'Sidebar line');
}

export function initSidebarTab() {
  const entry = (input, take) => {
    input.addEventListener('change', take);
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') {
        input.blur();
        showSidebar(sidebarHere()?.box);
      }
      if (e.key === 'Enter' || e.key === 'Escape') focusDocument();
    });
  };
  for (const name of Object.keys(FIELDS)) entry($(`sidebar-${name}`), () => takeField(name));
  entry($('sidebar-line-width'), takeLineWidth);
  const color = (id, title, none, now, change) => {
    $(id).addEventListener('mousedown', (e) => e.preventDefault());
    $(id).addEventListener('click', (e) => {
      const box = sidebarHere()?.box;
      if (!box) return;
      pickColor(e.currentTarget, title, now(box), none, (c) => change(c, box));
    });
  };
  color('sidebar-fill', 'Fill', 'No fill', (box) => box.fill, (fill) => set({ fill }, 'Sidebar fill'));
  color('sidebar-line', 'Line', 'No line', (box) => box.line?.color, (c, box) => set({ line: c ? { color: c, width: box.line?.width ?? 5 } : null }, 'Sidebar line'));
  on('units-changed', () => showSidebar(sidebarHere()?.box));
}
