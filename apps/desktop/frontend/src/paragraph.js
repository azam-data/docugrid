// Home > Paragraph (Phase WP): indents, line spacing and the space around
// the selected paragraphs, headings and lists, from buttons, a menu and a
// window. On the pages they act on what is selected there.
import { dialog } from './calc.js';
import { $, h, popMenu, show, toast } from './dom.js';
import { editorView, formatSelection } from './editor.js';
import { focusDocument, pagesText } from './pageedit.js';
import { formFields, heading, row } from './pageform.js';
import { FIRST_LINES, formatChange, formatFromForm, formFromFormat, indentBy, LINE_SPACINGS, spaceToggle, withFormat } from './paragraphmodel.js';
import { schema } from './schema.js';

/** The selected blocks that can be spaced, as `{ node, pos }`. */
function selectedBlocks() {
  const { doc, selection } = editorView().state;
  const blocks = [];
  doc.nodesBetween(selection.from, selection.to, (node, pos) => {
    if (node.type === schema.nodes.section) return true;
    if (node.type.spec.attrs?.format) blocks.push({ node, pos });
    return false;
  });
  return blocks;
}

/** Gives each selected block the format that `change` makes of its own. */
function changeFormat(change) {
  if (pagesText.inCell()) {
    toast('A table cell’s text is set out in Tables & Calc.');
    return;
  }
  formatSelection(() => {
    const view = editorView();
    const { tr } = view.state;
    for (const { node, pos } of selectedBlocks()) tr.setNodeAttribute(pos, 'format', change(node.attrs.format));
    if (tr.docChanged) view.dispatch(tr.setMeta('label', 'Paragraph spacing'));
  });
}

/** The first selected block, or null with a word on what to do. */
async function blockHere() {
  const node = pagesText.inCell() ? null : await pagesText.read(() => selectedBlocks()[0]?.node ?? null);
  if (!node) toast('Put the cursor in a paragraph, heading or list first.');
  return node;
}

export async function openParagraph() {
  const node = await blockHere();
  if (!node) return;
  const { attrs, type } = node;
  const { inputs, pick, number, read } = formFields('pf', formFromFormat(attrs.format));
  const rtl = attrs.dir === 'rtl' || (attrs.dir === 'auto' && attrs.lang === 'ar');
  const [start, end] = rtl ? ['Right (mm)', 'Left (mm)'] : ['Left (mm)', 'Right (mm)'];
  const by = number('by', 'By (mm)');
  const firstLine = row(pick('special', 'First line', FIRST_LINES), by);
  const form = h(
    'div',
    { class: 'page-setup' },
    heading('Space'),
    row(number('before', 'Above (pt)'), number('after', 'Below (pt)'), number('line', 'Line spacing (lines)')),
    h('p', { class: 'muted' }, 'Leave Above or Below empty for the report’s own space. Between two paragraphs, the larger of the two holds.'),
    heading('Indents'),
    row(number('start', start), number('end', end)),
    firstLine,
  );
  for (const id of ['before', 'after']) inputs[id].placeholder = 'Automatic';
  inputs.line.step = '0.05';
  const follow = () => show(by, inputs.special.value !== 'none');
  inputs.special.addEventListener('change', follow);
  follow();
  show(firstLine, type === schema.nodes.paragraph);
  dialog('Paragraph', form, [], 'Apply', () => {
    const { format, error } = formatFromForm(read());
    if (error) {
      toast(error, 'error');
      return false;
    }
    const change = formatChange(attrs.format, format);
    changeFormat((f) => withFormat(f, change));
    return true;
  });
}

async function spacingMenu(e) {
  const box = e.currentTarget.getBoundingClientRect();
  const node = await blockHere();
  if (!node) return;
  const { format } = node.attrs;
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
