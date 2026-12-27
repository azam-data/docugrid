// The report's own styles (Phase 12): named looks for paragraphs and words,
// made and changed in the Styles window (Home > Styles…) and given to the
// text from the style box. The app core keeps them in the theme
// (`save_style`, `remove_style`), or in the open document what it changes of
// one for itself (Phase MD); `ownstylesmodel.js` knows how they add up.
import { lookOfMarks } from './ast.js';
import { dialog } from './calc.js';
import { $, fill, h, show, toast } from './dom.js';
import { editorCommands, editorView, formatSelection } from './editor.js';
import { fontGroups } from './fontlist.js';
import { firstScope, lookIn, ownStyle, scopeChoice } from './lookscope.js';
import { sharesLook } from './lookscopemodel.js';
import { ALIGNS, carryStyle, formFromStyle, marksOver, shownAlign, shownFormat, shownMarks, styleFromForm, stylesByName, stylesCss, styleText } from './ownstylesmodel.js';
import { focusDocument, pagesText } from './pageedit.js';
import { formFields, heading, row, ticks } from './pageform.js';
import { paragraphForm, selectedBlocks } from './paragraph.js';
import { cleanFormat } from './paragraphmodel.js';
import { lookHere } from './quickdoc.js';
import { keptAttrs, schema } from './schema.js';
import { on, store } from './store.js';
import { changeTheme } from './themechange.js';

const KINDS = { paragraph: 'Paragraphs', character: 'Words' };

const stylesNow = () => store.state?.styles ?? {};

// ---------------------------------------------------------------- giving a style to text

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

/** Gives the selected paragraphs, headings and lists the style `id`. What
 * was set on their spacing gives way to it; a new page stays one. */
function giveParagraphs(id) {
  const style = stylesNow()[id];
  const view = editorView();
  const { tr } = view.state;
  for (const { node, pos } of selectedBlocks()) {
    const starts = shownFormat(node.attrs.format, stylesNow())?.page_break_before;
    const format = cleanFormat({ style: id, page_break_before: starts && !style.format?.page_break_before });
    if (node.type === schema.nodes.list) tr.setNodeAttribute(pos, 'format', format);
    else tr.setNodeMarkup(pos, schema.nodes.paragraph, { ...keptAttrs(node), format });
    uncover(tr, node, pos, style.text);
  }
  if (tr.docChanged) view.dispatch(tr.setMeta('label', 'Style'));
  view.focus();
}

/** Gives the selected words the style `id`, or takes it off when they have
 * it already. */
function giveWords(id) {
  const has = lookHere(editorView()).marks.some((m) => m.type === schema.marks.own_style && m.attrs.id === id);
  editorCommands.wordStyle(has ? null : id);
}

/** Gives the style `id` to what is selected, on the pages too. */
export function giveStyle(id) {
  const style = stylesNow()[id];
  if (!style) return;
  if (pagesText.inCell()) {
    toast('A table cell’s text is set out in Tables & Calc.');
    return;
  }
  formatSelection(() => (style.kind === 'paragraph' ? giveParagraphs(id) : giveWords(id)));
}

/** The look of the text at the cursor, as a style of `kind`. */
function lookAsStyle(kind) {
  const { marks } = lookHere(editorView());
  const node = selectedBlocks()[0]?.node;
  const look = lookOfMarks(marks);
  if (kind === 'character') return { kind, text: styleText(marksOver({ ...look, style: undefined }, stylesNow()[look.style]?.text)) };
  const format = shownFormat(node?.attrs.format, stylesNow());
  const align = node?.attrs.align ? shownAlign(node.attrs, stylesNow()) : 'start';
  return { kind, text: styleText(shownMarks(look, node?.attrs.format, stylesNow())), align, ...(format && { format }) };
}

// ---------------------------------------------------------------- the style box

/** Puts the styles in the style box, under the built-in ones. */
function fillBox() {
  const box = $('fmt-style');
  const now = box.value;
  for (const group of box.querySelectorAll('optgroup')) group.remove();
  for (const [kind, prefix, label] of [['paragraph', 'own:', 'My styles'], ['character', 'word:', 'My styles for words']]) {
    const styles = stylesByName(stylesNow(), kind);
    if (styles.length) box.append(h('optgroup', { label }, styles.map(([id, s]) => h('option', { value: prefix + id }, s.name))));
  }
  box.value = now;
  if (box.selectedIndex < 0) box.value = 'normal';
}

let sheet = null;
let shown = '';

/** The style box and the classic editor follow the report's styles. */
function followStyles() {
  const next = JSON.stringify(stylesNow());
  if (next === shown) return;
  shown = next;
  fillBox();
  // A sheet made here is allowed by the CSP, which has no inline styles.
  if (!sheet && 'adoptedStyleSheets' in document) {
    sheet = new CSSStyleSheet();
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  }
  sheet?.replaceSync(stylesCss(stylesNow()));
}

// ---------------------------------------------------------------- the window

const send = (cmd, args) => changeTheme(cmd, args, 'The styles could not be changed.');

/** How many texts of the report use the style `id`. */
function uses(id) {
  let count = 0;
  editorView().state.doc.descendants((node) => {
    if (node.attrs.format?.style === id || node.marks.some((m) => m.type === schema.marks.own_style && m.attrs.id === id)) count += 1;
  });
  return count;
}

/** Closes the window that is open, for another in its place. */
const next = (open) => window.setTimeout(open, 0);

/** The window for one style: the one with `id`, or a new one. `from` is
 * what the form starts with, and `scope` what the change is for. */
function openStyle(id, from, scope = 'file') {
  const here = scope === 'document';
  const words = from.kind === 'character';
  const { inputs, text, pick, number, color, tick, read } = formFields('os', formFromStyle(from));
  const fonts = fontGroups(store.fonts, from.text?.font).flatMap((g) => g.options.map((o) => [o.value, o.label]));
  const paragraph = words ? null : paragraphForm(from.format);
  const give = h('input', { id: 'os-give', type: 'checkbox', checked: true });
  /** `{ style }` as the form has it, or `{ error }`. */
  const readStyle = () => {
    const spaced = paragraph?.read() ?? {};
    return spaced.error ? spaced : styleFromForm(read(), from, spaced.format);
  };
  const choice =
    id &&
    scopeChoice({
      scope,
      own: ownStyle(store.state, id),
      style: id,
      pick: (other) => {
        const { style, error } = readStyle();
        if (error) {
          toast(error, 'error');
          return false;
        }
        openStyle(id, carryStyle(style, lookIn(scope).styles[id], lookIn(other).styles[id]), other);
        $(`look-scope-${other}`).focus();
        return true;
      },
      follow: () => openStyle(id, stylesNow()[id], 'document'),
    });
  const form = h(
    'div',
    { class: 'page-setup own-style' },
    choice,
    !id && sharesLook(store.state) && h('p', { class: 'muted' }, 'A new style is for all documents of the file. One document can change how it looks there afterwards.'),
    text('name', 'Name'),
    heading('Letters'),
    row(pick('font', 'Font', [['', 'The report’s font'], ...fonts]), number('size', 'Size (pt)'), number('spacing', 'Between letters (pt)')),
    row(tick('colored', 'A colour of its own'), color('color', 'Text colour')),
    row(tick('highlighted', 'Highlighted'), color('highlight', 'Highlight colour')),
    ticks(tick('bold', 'Bold'), tick('italic', 'Italic'), tick('underline', 'Underlined'), tick('strike', 'Struck through'), tick('small_caps', 'Small capitals')),
    !words && row(pick('align', 'Alignment', ALIGNS)),
    !words && h('details', { class: 'own-style-format', open: from.format ? true : null }, h('summary', null, 'Spacing, indents, borders and page flow'), paragraph.node),
    !id && h('label', { class: 'check-row' }, give, words ? ' Give it to the selected words' : ' Give it to the selected paragraphs'),
    id &&
      h(
        'button',
        {
          class: 'btn-subtle',
          type: 'button',
          title: 'Fill this in from the text at the cursor',
          onclick: () => openStyle(id, { ...lookAsStyle(from.kind), name: inputs.name.value }, scope),
        },
        'Take the look of the selected text',
      ),
  );
  inputs.name.maxLength = 80;
  inputs.name.disabled = here;
  if (here) inputs.name.title = 'A style has the same name in the whole file';
  inputs.size.placeholder = 'Usual';
  inputs.spacing.placeholder = 'Usual';
  for (const [on, of] of [['colored', 'color'], ['highlighted', 'highlight']]) {
    const follow = () => (inputs[of].disabled = !inputs[on].checked);
    inputs[on].addEventListener('change', follow);
    follow();
  }
  dialog(id ? 'Change a style' : `New style for ${words ? 'words' : 'paragraphs'}`, form, [], id ? 'Save' : 'Make it', async () => {
    const { style, error } = readStyle();
    if (error) {
      toast(error, 'error');
      return false;
    }
    if (!(await send('save_style', { ...(id && { id }), style, scope }))) return false;
    if (id) {
      next(openStyles);
    } else {
      const made = stylesByName(stylesNow(), style.kind).find(([, s]) => s.name === style.name);
      if (made && give.checked) giveStyle(made[0]);
      next(focusDocument);
    }
    return true;
  });
  (here ? inputs.font : inputs.name).focus();
}

function askRemove(id, style) {
  const n = uses(id);
  const used = n ? `${n === 1 ? 'One text uses' : `${n} texts use`} it, and will look as without it.` : 'No text uses it.';
  dialog(
    `Delete the style ${style.name}?`,
    `${used}${store.state.documents > 1 ? ' That is in this document: the style goes from the whole file, and others may use it too.' : ''} Undo brings it back.`,
    [],
    'Delete',
    async () => {
      if (!(await send('remove_style', { id }))) return false;
      next(openStyles);
      return true;
    },
    true,
  );
}

/** The Styles window: the report's own styles, to give to the text, change,
 * delete and add to. */
export function openStyles() {
  const button = (words, run, tip) => h('button', { class: 'btn-subtle', type: 'button', title: tip ?? null, onclick: run }, words);
  const close = () => show($('modal-calc'), false);
  const own = (id) => ownStyle(store.state, id).join(', ');
  const line = ([id, style]) =>
    h(
      'div',
      { class: 'own-style-row', dataset: { style: id } },
      h('span', { class: 'own-style-name' }, style.name, own(id) && h('span', { class: 'muted', title: `This document’s own: ${own(id)}` }, ' · changed here')),
      button('Use', () => {
        close();
        giveStyle(id);
        focusDocument();
      }, style.kind === 'paragraph' ? 'Give it to the selected paragraphs' : 'Give it to the selected words'),
      button('Change…', () => {
        const scope = firstScope(ownStyle(store.state, id));
        openStyle(id, lookIn(scope).styles[id], scope);
      }),
      button('Delete…', () => askRemove(id, style)),
    );
  const group = (kind) => {
    const styles = stylesByName(stylesNow(), kind);
    return [
      heading(KINDS[kind]),
      styles.map(line),
      !styles.length && h('p', { class: 'muted' }, 'None yet.'),
      button(kind === 'paragraph' ? 'New style for paragraphs…' : 'New style for words…', () => openStyle(null, { ...lookAsStyle(kind), name: '' }), 'Starts with the look of the text at the cursor'),
    ];
  };
  const list = h(
    'div',
    { class: 'page-setup own-styles' },
    h('p', { class: 'muted' }, 'A style is a look with a name. Pick one from the style box; when you change it here, all the text that uses it changes too.'),
    group('paragraph'),
    group('character'),
  );
  dialog('Styles', list, [], 'Close', () => {
    next(focusDocument);
    return true;
  });
}

export function initOwnStyles() {
  on('state', followStyles);
  $('fmt-style').addEventListener('change', (e) => {
    const [kind, id] = e.target.value.split(':');
    if (!id) return;
    // The box shows the paragraph's style, not the words'.
    if (kind === 'word') fillBox();
    giveStyle(id);
  });
  $('fmt-styles').addEventListener('mousedown', (e) => e.preventDefault());
  $('fmt-styles').addEventListener('click', openStyles);
}
