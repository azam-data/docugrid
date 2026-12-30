// What the Insert tab puts in the text, as the app core's `insert` command
// (gap 6): `editor.js` shows the new block at once and sends this in place of
// it, and the core's block is what counts. `docs/samples/insert-cases.json`
// holds this and `insert_ops.rs` in the core to the same blocks. No page and
// no state, so it is unit tested.
import { DIVIDER } from './paragraphmodel.js';

const BOXES = { sidebar: 'sidebar', quote: 'pull_quote', key_figure: 'key_figure' };

/** The core's `kind` for a box of the window's `kind` (`sidebarmodel.js`). */
export const boxKind = (kind) => BOXES[kind] ?? null;

/** A caption's inlines as the words `insert` takes, with live values in
 * braces; null when it has more than that (a mark, a note). */
function words(inlines = []) {
  let out = '';
  for (const i of inlines) {
    if (i.type === 'text' && !Object.keys(i.marks ?? {}).length && !i.track) out += i.text.replace(/\{/g, '{{');
    else if (i.type === 'data_pill' && !i.track) out += `{${i.reference}}`;
    else return null;
  }
  return out;
}

/** Whether `format` (a block's) is the Insert tab's divider and nothing else. */
const isDivider = (format) => JSON.stringify(format ?? null) === JSON.stringify(DIVIDER);

/** The `insert` command, without its place, that makes `block` (a block of
 * the document as the core writes it, `ast.js`), or null when it is more
 * than the command makes. */
export function insertAsk(block) {
  const c = block.content;
  const plain = !block.sidebar && !block.dir && !block.lang && block.span == null;
  if (!plain) return null;
  const withCaption = (ask) => {
    const caption = words(c.caption);
    if (caption === null) return null;
    return caption ? { ...ask, caption } : ask;
  };
  switch (c.type) {
    case 'page_break':
      return { kind: 'page_break' };
    case 'column_break':
      return { kind: 'column_break' };
    case 'index':
      return { kind: 'index' };
    case 'bibliography':
      return c.all ? null : { kind: 'bibliography' };
    case 'equation':
      return { kind: 'equation', latex: c.latex };
    case 'contents':
      return { kind: 'contents', ...(c.list && c.list !== 'headings' && { list: c.list }), ...(c.title != null && { title: c.title }), ...(c.levels != null && { levels: c.levels }) };
    case 'paragraph':
      return isDivider(block.format) && !c.inlines.length && (c.style ?? 'normal') === 'normal' && (!c.align || c.align === 'start') ? { kind: 'divider' } : null;
    case 'table':
      return (c.layout ?? 'fit_margin') === 'fit_margin' && (c.lines ?? 'all') === 'all' ? withCaption({ kind: 'table', table: c.table }) : null;
    case 'chart':
      return (c.width ?? 'full_margin') === 'full_margin' && (c.place ?? 'center') === 'center' && !c.wrap ? withCaption({ kind: 'chart', chart: c.chart }) : null;
    case 'image': {
      if (c.crop || c.rotate || c.border || c.width != null || (c.place ?? 'center') !== 'center' || c.wrap) return null;
      const ask = withCaption({ kind: 'picture', picture: c.asset });
      return ask && c.alt ? { ...ask, alt: c.alt } : ask;
    }
    default:
      return null;
  }
}
