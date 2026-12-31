// Headings, lists and formatting (gap 5): what the Home tab and the keys do
// to the text. The app core works these out (`restyle.rs` in
// crates/docugrid-ast); each edit made here shows the same at once and carries
// the core's named command for it (`ask`), which `editor.js` sends in place of
// the changed blocks. `docs/samples/restyle-cases.json` holds both to the same
// results. No page and no state of its own, so it is unit tested.
import { toggleMark } from 'prosemirror-commands';
import { TextSelection } from 'prosemirror-state';
import { AddMarkStep } from 'prosemirror-transform';
import { newBlockId } from './ast.js';
import { flatItems } from './listmodel.js';
import { alignAttrs, formatToShow, shownFormat, styleText, withoutStyle } from './ownstylesmodel.js';
import { cleanFormat, formatChange, listPart } from './paragraphmodel.js';
import { forOthers, keptAttrs, listOf, schema } from './schema.js';

/** The command of the app core that `tr` is, for `editor.js` to send. */
const asks = (tr, ask) => tr.setMeta('ask', ask);

/** The blocks that the command `ask` changes or makes. */
export const askedBlocks = ({ block, blocks = [], places = [], ids = [] }) => new Set([...(block ? [block] : []), ...blocks, ...places.map((p) => p.block), ...ids]);

/** Whether `commands` (what an edit did to the document) are no more than
 * what `ask` does, so that it can go in their place. */
export function isAsked(ask, commands) {
  const known = askedBlocks(ask);
  return commands.every((c) => ['replace_block', 'insert_block', 'set_block_format'].includes(c.op) && known.has(c.block.id ?? c.block));
}

/** The place for a resolved position, or null outside a paragraph's,
 * heading's or list item's text: see `pageText` in `editor.js`. */
export function textPlace($pos) {
  const node = $pos.parent;
  if ($pos.depth === 2 && (node.type === schema.nodes.paragraph || node.type === schema.nodes.heading)) {
    return { block: node.attrs.id, slot: 'body', offset: $pos.parentOffset };
  }
  // doc > section > list > list_item > item_text, with a sublist >
  // list_item pair for each level down.
  if (node.type !== schema.nodes.item_text || $pos.depth < 4 || $pos.depth % 2 || $pos.node(2).type !== schema.nodes.list) return null;
  const path = [];
  for (let d = 2; d < $pos.depth; d += 2) path.push($pos.index(d));
  return { block: $pos.node(2).attrs.id, slot: { item: path }, offset: $pos.parentOffset };
}

/** The text from `from` to `to` as the places that `format_text` takes. */
export function placesIn(doc, from, to) {
  const out = [];
  doc.nodesBetween(from, to, (node, pos) => {
    if (!node.isTextblock) return true;
    const [start, end] = [Math.max(from, pos + 1), Math.min(to, pos + 1 + node.content.size)];
    const at = start < end && textPlace(doc.resolve(start));
    if (at) out.push({ block: at.block, slot: at.slot, start: at.offset, end: at.offset + end - start });
    return false;
  });
  return out;
}

// ---------------------------------------------------------------- words

/** What a mark is called in `format_text`, and what takes it off. */
const FIELDS = {
  own_style: ['style', 'none', (a) => a.id],
  color: ['color', 'none'],
  highlight: ['highlight', 'none'],
  font: ['font', 'none'],
  size: ['size_half_pt', 0, (a) => Number(a.value)],
  script: ['script', 'none'],
  letter_spacing: ['letter_spacing_tenths_pt', 0, (a) => Number(a.value)],
  link: ['link', 'none', (a) => a.href],
};

const SWITCHES = ['bold', 'italic', 'underline', 'strike', 'small_caps'];

const asksWords = (tr, from, to, look) => asks(tr, { cmd: 'format_text', places: placesIn(tr.doc, from, to), ...look });

/** `state` with the mark `type` (with `attrs`) on the selected words in place
 * of one they have, or without it (`attrs` null); with nothing selected, for
 * what is typed next. `range` is instead of the selection. */
export function wordsMarked(state, type, attrs, range = null) {
  const { from, to } = range ?? state.selection;
  const mark = schema.marks[type];
  const { tr } = state;
  if (from === to) return attrs ? tr.addStoredMark(mark.create(attrs)) : tr.removeStoredMark(mark);
  tr.removeMark(from, to, mark);
  if (attrs) tr.addMark(from, to, mark.create(attrs));
  const [field, none, read = (a) => a.value] = FIELDS[type];
  return asksWords(tr, from, to, { [field]: attrs ? read(attrs) : none });
}

/** A command that turns bold and the like on or off. */
export const switchMark = (type) => (state, dispatch, view) => {
  const { from, to } = state.selection;
  const give = (tr) => {
    if (!tr.docChanged) return dispatch(tr);
    const on = tr.steps.some((s) => s instanceof AddMarkStep && s.mark.type === schema.marks[type]);
    return dispatch(asksWords(tr, from, to, { [type]: on }));
  };
  return toggleMark(schema.marks[type])(state, dispatch && give, view);
};

/** Takes all formatting off the selected words, but not a link. */
export function wordsCleared(state) {
  const { from, to } = state.selection;
  const { tr } = state;
  for (const name of [...SWITCHES, ...Object.keys(FIELDS)]) if (name !== 'link') tr.removeMark(from, to, schema.marks[name]);
  return asksWords(tr, from, to, { clear: true });
}

// ---------------------------------------------------------------- paragraphs

/** The selected blocks for which `has` says so, as `{ node, pos }`. */
function blocksIn({ doc, selection }, has) {
  const out = [];
  doc.nodesBetween(selection.from, selection.to, (node, pos) => {
    if (node.type === schema.nodes.section) return true;
    if (has(node.type.spec.attrs ?? {})) out.push({ node, pos });
    return false;
  });
  return out;
}

/** The selected paragraphs, headings and lists. */
export const textBlocks = (state) => blocksIn(state, (attrs) => attrs.format);

const idsOf = (blocks) => blocks.map(({ node }) => node.attrs.id);
const asksParagraphs = (tr, blocks, look) => asks(tr, { cmd: 'format_paragraphs', blocks: idsOf(blocks), ...look });

/** Aligns the selected paragraphs and headings. */
export function aligned(state, align, styles) {
  const { tr } = state;
  const blocks = blocksIn(state, (attrs) => attrs.align);
  for (const { node, pos } of blocks) tr.setNodeMarkup(pos, null, { ...node.attrs, ...alignAttrs(align, node.attrs.format, styles) });
  return asksParagraphs(tr, blocks, { align }).setMeta('label', 'Alignment');
}

/** The change `of` a format as the fields of `format_paragraphs`, or null
 * when it has no field for a part of it (tabs, borders). */
export function spacingFields(of) {
  const parts = { space_before_pt: 'space_before', space_after_pt: 'space_after', line_percent: 'line_spacing', shading: 'shading' };
  const off = { indent_start_tenths_mm: 0, indent_end_tenths_mm: 0, first_line_tenths_mm: 0, keep_with_next: false, keep_together: false, page_break_before: false };
  const out = {};
  const automatic = [];
  for (const [key, value] of Object.entries(of)) {
    if (value === undefined && parts[key]) automatic.push(parts[key]);
    else if (key in parts || key in off) out[key] = value ?? off[key];
    else return null;
  }
  return { ...out, ...(automatic.length && { automatic }) };
}

/** Gives each selected block the format that `change` makes of the one it
 * shows; what its style gives it stays the style's. */
export function spaced(state, change, styles) {
  const { tr } = state;
  const changed = [];
  const looks = new Map();
  for (const { node, pos } of textBlocks(state)) {
    const shown = shownFormat(node.attrs.format, styles);
    const next = cleanFormat(change(shown));
    const fields = formatChange(shown, next);
    if (!Object.keys(fields).length) continue;
    tr.setNodeAttribute(pos, 'format', formatToShow(next, node.attrs.format, styles));
    changed.push({ node });
    looks.set(JSON.stringify(Object.entries(fields)), fields);
  }
  // Blocks that change each in its own way go as they are.
  const look = looks.size === 1 ? spacingFields([...looks.values()][0]) : null;
  if (look) asksParagraphs(tr, changed, look);
  return tr.setMeta('label', 'Paragraph spacing');
}

/** Takes from the words of a paragraph what is set on all of them and the
 * style sets too: it would hide the style. */
function uncover(tr, node, pos, text) {
  const words = [];
  node.descendants((n) => n.isText && words.push(n));
  const set = styleText(text);
  const keys = { small_caps: 'small_caps', size: 'size_half_pt', letter_spacing: 'letter_spacing_tenths_pt' };
  for (const mark of words[0]?.marks ?? []) {
    const key = keys[mark.type.name] ?? mark.type.name;
    if (set[key] !== undefined && words.every((w) => mark.isInSet(w.marks))) tr.removeMark(pos, pos + node.nodeSize, mark.type);
  }
}

/** Gives the selected paragraphs, headings and lists the report's own style
 * `id`. What was set on their spacing gives way to it; a new page stays one. */
export function styleGiven(state, id, styles) {
  const style = styles[id];
  const { tr } = state;
  const blocks = textBlocks(state);
  for (const { node, pos } of blocks) {
    const starts = shownFormat(node.attrs.format, styles)?.page_break_before;
    const format = cleanFormat({ style: id, page_break_before: starts && !style.format?.page_break_before });
    if (node.type === schema.nodes.list) tr.setNodeAttribute(pos, 'format', format);
    else tr.setNodeMarkup(pos, schema.nodes.paragraph, { ...keptAttrs(node), format });
    uncover(tr, node, pos, style.text);
  }
  return asksParagraphs(tr, blocks, { style: id }).setMeta('label', 'Style');
}

/** The block `{ node, pos }` with another direction or language. */
export function blockSet(state, { node, pos }, attrs) {
  const look = { ...('dir' in attrs && { direction: attrs.dir }), ...('lang' in attrs && { language: attrs.lang ?? 'none' }) };
  return asksParagraphs(state.tr.setNodeMarkup(pos, null, { ...node.attrs, ...attrs }), [{ node }], look);
}

// ---------------------------------------------------------------- what a block is

const asksKind = (tr, node, kind, ids) => asks(tr, { cmd: 'set_text_kind', blocks: [node.attrs.id], kind, ...(ids?.length && { ids }) });

/** The block `{ node, pos }` as a paragraph or heading: `value` is `h1` to
 * `h6`, or a paragraph's own look. A list only loses a style of the report's
 * own; null when there is nothing to do. */
export function kindSet(state, { node, pos }, value) {
  const { tr } = state;
  const format = withoutStyle(node.attrs.format);
  if (!node.isTextblock) {
    if (!node.attrs.format?.style) return null;
    return asksParagraphs(tr.setNodeAttribute(pos, 'format', format), [{ node }], { style: 'none' });
  }
  const { align } = node.attrs;
  if (value.startsWith('h')) {
    const level = Number(value.slice(1));
    tr.setNodeMarkup(pos, schema.nodes.heading, { ...keptAttrs(node), format: forOthers(format), level, align });
    return asksKind(tr, node, `heading_${level}`).setMeta('label', 'Heading');
  }
  tr.setNodeMarkup(pos, schema.nodes.paragraph, { ...keptAttrs(node), format, style: value, align });
  return asksKind(tr, node, value === 'normal' ? 'paragraph' : value).setMeta('label', 'Paragraph');
}

/** The block `{ node, pos }` as a list, or a list as one of the other kind,
 * or, when it is of that kind already, as paragraphs. */
export function listToggled(state, { node, pos }, ordered) {
  const { tr } = state;
  const kind = ordered ? 'numbers' : 'bullets';
  if (node.isTextblock) {
    tr.replaceWith(pos, pos + node.nodeSize, listOf(node, ordered));
    tr.setSelection(TextSelection.near(tr.doc.resolve(pos + 3)));
    return asksKind(tr, node, kind).setMeta('label', 'List');
  }
  if (node.attrs.ordered !== ordered) {
    tr.setNodeMarkup(pos, null, { ...node.attrs, ordered, look: null });
    return asksKind(tr, node, kind).setMeta('label', 'List');
  }
  // The first paragraph keeps the list's id.
  const kept = keptAttrs(node);
  const items = flatItems(node);
  const ids = items.slice(1).map(newBlockId);
  const paras = items.map((li, i) => {
    const own = { ...kept, track: li.firstChild.attrs.track, format: listPart(kept.format, i, items.length) };
    return schema.nodes.paragraph.create(i === 0 ? own : { ...own, id: ids[i - 1], span: null }, li.firstChild.content);
  });
  tr.replaceWith(pos, pos + node.nodeSize, paras);
  return asksKind(tr, node, 'paragraph', ids).setMeta('label', 'Paragraph');
}
