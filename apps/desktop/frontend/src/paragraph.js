// Home > Paragraph (Phase WP): indents, line spacing, the space around, tab
// stops, page flow, borders and shading of the selected paragraphs, headings
// and lists, from buttons, a menu and a window; and a divider line. On the
// pages they act on what is selected there.
import { dialog } from './calc.js';
import { $, h, popMenu, show, toast } from './dom.js';
import { editorCommands, editorView, formatSelection } from './editor.js';
import { focusDocument, pagesText } from './pageedit.js';
import { formFields, heading, row, ticks } from './pageform.js';
import { BORDER_STYLES, borderEdges, DROP_CAPS, FIRST_LINES, FLOWS, formatChange, formatFromForm, formFromFormat, indentBy, LINE_SPACINGS, spaceToggle, TAB_LEADERS, tabAligns, tabRows, withFormat } from './paragraphmodel.js';
import { formatToShow, shownFormat } from './ownstylesmodel.js';
import { schema } from './schema.js';
import { store } from './store.js';
import { lengthInput, readLength, windowUnit } from './units.js';
import { lengthText, unitName } from './unitsmodel.js';

/** The selected blocks that can be spaced, as `{ node, pos }`. */
export function selectedBlocks() {
  const { doc, selection } = editorView().state;
  const blocks = [];
  doc.nodesBetween(selection.from, selection.to, (node, pos) => {
    if (node.type === schema.nodes.section) return true;
    if (node.type.spec.attrs?.format) blocks.push({ node, pos });
    return false;
  });
  return blocks;
}

/** Gives each selected block the format that `change` makes of the one it
 * shows; what its style gives it stays the style's. */
export function changeFormat(change) {
  if (pagesText.inCell()) {
    toast('A table cell’s text is set out in Tables & Calc.');
    return;
  }
  formatSelection(() => {
    const view = editorView();
    const { tr } = view.state;
    const styles = store.state?.styles;
    for (const { node, pos } of selectedBlocks()) {
      const { format } = node.attrs;
      tr.setNodeAttribute(pos, 'format', formatToShow(change(shownFormat(format, styles)), format, styles));
    }
    if (tr.docChanged) view.dispatch(tr.setMeta('label', 'Paragraph spacing'));
  });
}

/** The first selected block that can be spaced, or null. */
export async function spacedBlock() {
  return pagesText.inCell() ? null : pagesText.read(() => selectedBlocks()[0]?.node ?? null);
}

/** The first selected block, or null with a word on what to do. */
async function blockHere() {
  const node = await spacedBlock();
  if (!node) toast('Put the cursor in a paragraph, heading or list first.');
  return node;
}

/** Whether a block's text runs right to left. */
export const isRtl = (attrs) => attrs.dir === 'rtl' || (attrs.dir === 'auto' && attrs.lang === 'ar');

/** The window's rows of tab stops: a place, how the text stands there and
 * what fills the room, with a button to take each away. `rows()` reads
 * them. */
function tabEditor(format, rtl) {
  const list = h('div', { class: 'tab-rows' });
  const options = (choices) => choices.map(([value, text]) => h('option', { value }, text));
  const add = (r) => {
    const mm = lengthInput(r.mm, { min: '0', 'aria-label': `Tab stop place (${unitName(windowUnit())})` });
    const align = h('select', { 'aria-label': 'Tab stop kind' }, options(tabAligns(rtl)));
    const leader = h('select', { 'aria-label': 'Tab stop leader' }, options(TAB_LEADERS));
    align.value = r.align;
    leader.value = r.leader;
    const line = h('div', { class: 'ps-row tab-row' }, mm, align, leader);
    line.append(h('button', { class: 'btn-subtle', type: 'button', title: 'Take this stop away', onclick: () => line.remove() }, '✕'));
    list.append(line);
  };
  for (const r of tabRows(format)) add(r);
  const more = h('button', { class: 'btn-subtle', type: 'button', onclick: () => add({ mm: '', align: 'start', leader: 'none' }) }, 'Add a stop');
  const rows = () =>
    [...list.querySelectorAll('.tab-row')].map((line) => {
      const [mm, align, leader] = line.querySelectorAll('input, select');
      return { mm: mm.value.trim() === '' ? '' : readLength(mm), align: align.value, leader: leader.value };
    });
  return { node: h('div', null, list, more), rows };
}

/** The form of a paragraph's `format`: `{ node, read }`, where `read()` gives
 * `{ format }` or `{ error }`. */
export function paragraphForm(format, { rtl = false, isParagraph = true } = {}) {
  const { inputs, pick, number, length, tick, color, read } = formFields('pf', formFromFormat(format));
  const unit = windowUnit();
  const u = unitName(unit);
  const tabs = tabEditor(format, rtl);
  const [start, end] = rtl ? ['Right', 'Left'] : ['Left', 'Right'];
  const by = length('by', `By (${u})`);
  const firstLine = row(pick('special', 'First line', FIRST_LINES), by);
  const form = h(
    'div',
    { class: 'page-setup' },
    heading('Space'),
    row(number('before', 'Above (pt)'), number('after', 'Below (pt)'), number('line', 'Line spacing (lines)')),
    h('p', { class: 'muted' }, 'Leave Above or Below empty for the report’s own space. Between two paragraphs, the larger of the two holds.'),
    heading('Indents'),
    row(length('start', `${start} (${u})`), length('end', `${end} (${u})`)),
    firstLine,
    heading('Page flow'),
    ticks(...FLOWS.map(([id, words]) => tick(id, words))),
    heading('Border and shading'),
    ticks(...borderEdges(rtl).map(([edge, words]) => tick(`edge_${edge}`, words))),
    row(pick('border_style', 'Line', BORDER_STYLES), number('border_width', 'Thickness (points)'), color('border_color', 'Colour'), length('border_padding', `From the text (${u})`)),
    row(tick('shaded', 'Shade it'), color('shading', 'Shading')),
    heading('Lines and words'),
    ticks(tick('no_line_numbers', 'No line numbers'), tick('no_hyphenation', 'Don’t hyphenate')),
    isParagraph && row(pick('drop_cap', 'Large first letter', DROP_CAPS.map(([n, words]) => [String(n), words]))),
    isParagraph && heading('Tab stops'),
    isParagraph && h('p', { class: 'muted' }, `From the column’s start, in ${u}. Past the last stop, a tab goes to the next ${lengthText(12.7, unit)}. Click the ruler over the page to add a stop; drag one off it to take it away.`),
    isParagraph && tabs.node,
  );
  for (const id of ['before', 'after']) inputs[id].placeholder = 'Automatic';
  inputs.line.step = '0.05';
  const shade = () => (inputs.shading.disabled = !inputs.shaded.checked);
  inputs.shaded.addEventListener('change', shade);
  shade();
  const follow = () => show(by, inputs.special.value !== 'none');
  inputs.special.addEventListener('change', follow);
  follow();
  show(firstLine, isParagraph);
  return { node: form, read: () => formatFromForm({ ...read(), tabs: isParagraph ? tabs.rows() : tabRows(format) }, unit) };
}

/** The Paragraph window, on the first selected block. */
export async function openParagraph() {
  const node = await blockHere();
  if (!node) return;
  const shown = shownFormat(node.attrs.format, store.state?.styles);
  const form = paragraphForm(shown, { rtl: isRtl(node.attrs), isParagraph: node.type === schema.nodes.paragraph });
  dialog('Paragraph', form.node, [], 'Apply', () => {
    const { format, error } = form.read();
    if (error) {
      toast(error, 'error');
      return false;
    }
    const change = formatChange(shown, format);
    changeFormat((f) => withFormat(f, change));
    return true;
  });
}

async function spacingMenu(e) {
  const box = e.currentTarget.getBoundingClientRect();
  const node = await blockHere();
  if (!node) return;
  const format = shownFormat(node.attrs.format, store.state?.styles);
  const now = format?.line_percent ?? 100;
  const lines = LINE_SPACINGS.map((p) => [
    `${p === now ? '✓ ' : ''}${(p / 100).toFixed(p % 10 ? 2 : 1)} lines`,
    () => changeFormat((f) => withFormat(f, { line_percent: p === 100 ? undefined : p })),
  ]);
  const space = (id, words) => {
    const { set, change } = spaceToggle(format, id);
    return [`${set ? 'Remove' : 'Add'} space ${words}`, () => changeFormat((f) => withFormat(f, change))];
  };
  popMenu(
    [
      ...lines,
      null,
      space('space_before_pt', 'above'),
      space('space_after_pt', 'below'),
      ['Automatic spacing', () => changeFormat((f) => withFormat(f, { space_before_pt: undefined, space_after_pt: undefined, line_percent: undefined }))],
      null,
      ['Paragraph window…', openParagraph],
      ['Insert a divider line', () => editorCommands.divider()],
    ],
    box.left,
    box.bottom + 4,
    'Line and paragraph spacing',
    focusDocument,
  );
}

export function initParagraph() {
  const buttons = {
    'fmt-indent-less': () => changeFormat((f) => indentBy(f, -1)),
    'fmt-indent-more': () => changeFormat((f) => indentBy(f, 1)),
    'fmt-spacing': spacingMenu,
  };
  for (const [id, run] of Object.entries(buttons)) {
    $(id).addEventListener('mousedown', (e) => e.preventDefault());
    $(id).addEventListener('click', run);
  }
}
