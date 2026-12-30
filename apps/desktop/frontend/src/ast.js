// AST (Rust) <-> editor document, and editor changes -> AST commands.
import { toAst } from './sparklinemodel.js';
import { cleanLook } from './listlook.js';
import { cleanFormat } from './paragraphmodel.js';
import { cleanSidebar } from './sidebarmodel.js';
import { schema, isSafeLink, COLOR_RE } from './schema.js';
import { randomHex } from './dom.js';

export const newBlockId = () => `b${randomHex(12)}`;
export const newSectionId = () => `s${randomHex(12)}`;

// ---------- AST -> editor ----------

function marksFrom(m) {
  if (!m) return [];
  const out = [];
  if (m.style) out.push(schema.marks.own_style.create({ id: m.style }));
  if (m.bold) out.push(schema.marks.bold.create());
  if (m.italic) out.push(schema.marks.italic.create());
  if (m.underline) out.push(schema.marks.underline.create());
  if (m.strike) out.push(schema.marks.strike.create());
  if (m.color) out.push(schema.marks.color.create({ value: m.color }));
  if (m.highlight) out.push(schema.marks.highlight.create({ value: m.highlight }));
  if (m.font) out.push(schema.marks.font.create({ value: m.font }));
  if (m.size_half_pt) out.push(schema.marks.size.create({ value: m.size_half_pt }));
  if (m.script) out.push(schema.marks.script.create({ value: m.script }));
  if (m.small_caps) out.push(schema.marks.small_caps.create());
  if (m.letter_spacing_tenths_pt) out.push(schema.marks.letter_spacing.create({ value: m.letter_spacing_tenths_pt }));
  if (m.link) out.push(schema.marks.link.create({ href: m.link }));
  if (m.index) out.push(schema.marks.index_term.create({ term: m.index.term, sub: m.index.sub ?? null }));
  for (const id of m.comments || []) out.push(schema.marks.comment.create({ id }));
  out.push(...trackFrom(m.track));
  if (m.formatted) out.push(schema.marks.formatted.create({ author: m.formatted.author, at: m.formatted.at, was: m.formatted.was || {} }));
  return out;
}

/** Tracked changes, on a text or on any other inline. */
const trackFrom = (track) => ['inserted', 'deleted'].filter((k) => track?.[k]).map((k) => schema.marks[k].create(track[k]));

export function inlinesToNodes(inlines) {
  const out = [];
  for (const i of inlines || []) {
    const add = (node) => out.push(i.track ? node.mark(trackFrom(i.track)) : node);
    switch (i.type) {
      case 'text':
        if (i.text) out.push(schema.text(i.text, marksFrom(i.marks)));
        break;
      case 'data_pill':
        add(schema.nodes.data_pill.create({ reference: i.reference }));
        break;
      case 'citation':
        add(schema.nodes.citation.create({ source: i.source, pages: i.pages ?? null }));
        break;
      case 'sparkline':
        add(schema.nodes.sparkline.create({ reference: i.reference, style: i.style || 'line', color: i.color || null }));
        break;
      case 'math':
        add(schema.nodes.math_inline.create({ latex: i.latex }));
        break;
      case 'cross_ref':
        add(schema.nodes.cross_ref.create({ target: i.target }));
        break;
      case 'footnote':
        add(schema.nodes.footnote.create({ inlines: i.inlines, endnote: Boolean(i.endnote) }));
        break;
      case 'line_break':
        add(schema.nodes.line_break.create());
        break;
      default:
        break;
    }
  }
  return out;
}

function itemsToNodes(items) {
  return items.map((it) => {
    const parts = [schema.nodes.item_text.create({ track: it.track ?? null }, inlinesToNodes(it.inlines))];
    if (it.children && it.children.length) parts.push(schema.nodes.sublist.create(null, itemsToNodes(it.children)));
    return schema.nodes.list_item.create(null, parts);
  });
}

export function blockToNode(b) {
  const base = { id: b.id, dir: b.dir || 'auto', lang: b.lang || null, span: typeof b.span === 'boolean' ? b.span : null, track: b.track ?? null };
  const text = { ...base, format: cleanFormat(b.format), sidebar: cleanSidebar(b.sidebar) };
  const c = b.content;
  switch (c.type) {
    case 'paragraph':
      return schema.nodes.paragraph.create({ ...text, style: c.style || 'normal', align: c.align || 'start' }, inlinesToNodes(c.inlines));
    case 'heading':
      return schema.nodes.heading.create({ ...text, level: c.level, align: c.align || 'start' }, inlinesToNodes(c.inlines));
    case 'list':
      return schema.nodes.list.create({ ...text, ordered: c.ordered, look: cleanLook(c.look, c.ordered) }, itemsToNodes(c.items.length ? c.items : [{ inlines: [] }]));
    case 'table':
      return schema.nodes.table_ref.create({ ...base, table: c.table, layout: c.layout || 'fit_margin', lines: c.lines || 'all', caption: c.caption || [] });
    case 'chart':
      return schema.nodes.chart_ref.create({ ...base, chart: c.chart, width: c.width || 'full_margin', place: c.place || 'center', wrap: Boolean(c.wrap), caption: c.caption || [] });
    case 'equation':
      return schema.nodes.equation.create({ ...base, latex: c.latex });
    case 'image':
      return schema.nodes.image.create({ ...base, asset: c.asset, alt: c.alt, crop: c.crop || null, rotate: c.rotate || 0, border: c.border || null, width: c.width || null, place: c.place || 'center', wrap: Boolean(c.wrap), caption: c.caption || [] });
    case 'page_break':
      return schema.nodes.page_break.create(base);
    case 'column_break':
      return schema.nodes.column_break.create(base);
    case 'index':
      return schema.nodes.index.create(base);
    case 'contents':
      return schema.nodes.contents.create({ ...base, list: c.list || 'headings', title: c.title ?? null, levels: c.levels ?? null });
    case 'bibliography':
      return schema.nodes.bibliography.create({ ...base, all: Boolean(c.all) });
    default:
      return schema.nodes.paragraph.create(base);
  }
}

export function docToNode(doc) {
  const sections = doc.sections.map((s) => {
    const blocks = s.blocks.map(blockToNode);
    if (!blocks.length) blocks.push(schema.nodes.paragraph.create({ id: null }));
    return schema.nodes.section.create({ id: s.id, master_page: s.master_page, title: s.title ?? null, columns: s.columns ?? null, canvas: s.canvas ?? null }, blocks);
  });
  return schema.nodes.doc.create(null, sections);
}

// ---------- editor -> AST ----------

function marksTo(marks) {
  const m = {};
  for (const mk of marks) {
    switch (mk.type.name) {
      case 'own_style':
        m.style = mk.attrs.id;
        break;
      case 'bold':
      case 'italic':
      case 'underline':
      case 'strike':
      case 'small_caps':
        m[mk.type.name] = true;
        break;
      case 'color':
        if (COLOR_RE.test(mk.attrs.value)) m.color = mk.attrs.value;
        break;
      case 'highlight':
        if (COLOR_RE.test(mk.attrs.value)) m.highlight = mk.attrs.value;
        break;
      case 'font':
        m.font = mk.attrs.value;
        break;
      case 'size':
        m.size_half_pt = Number(mk.attrs.value);
        break;
      case 'script':
        m.script = mk.attrs.value;
        break;
      case 'letter_spacing':
        m.letter_spacing_tenths_pt = Number(mk.attrs.value);
        break;
      case 'link':
        if (isSafeLink(mk.attrs.href)) m.link = mk.attrs.href;
        break;
      case 'index_term':
        m.index = mk.attrs.sub ? { term: mk.attrs.term, sub: mk.attrs.sub } : { term: mk.attrs.term };
        break;
      case 'comment':
        m.comments = [...(m.comments || []), mk.attrs.id].sort();
        break;
      case 'inserted':
      case 'deleted':
        m.track = { ...m.track, [mk.type.name]: { author: mk.attrs.author, at: mk.attrs.at } };
        break;
      case 'formatted':
        m.formatted = { author: mk.attrs.author, at: mk.attrs.at, was: mk.attrs.was };
        break;
      default:
        break;
    }
  }
  return m;
}

/** How words with `marks` look, as AST marks: without what is about them
 * and does not show. */
export function lookOfMarks(marks) {
  const { comments, index, track, formatted, ...look } = marksTo(marks);
  return look;
}

export function nodesToInlines(node) {
  const out = [];
  node.forEach((child) => {
    if (child.isText) {
      const marks = marksTo(child.marks);
      const prev = out[out.length - 1];
      const item = Object.keys(marks).length ? { type: 'text', text: child.text, marks } : { type: 'text', text: child.text };
      if (prev && prev.type === 'text' && JSON.stringify(prev.marks || {}) === JSON.stringify(item.marks || {})) {
        prev.text += child.text;
      } else {
        out.push(item);
      }
      return;
    }
    const { track } = marksTo(child.marks);
    const put = (inline) => out.push(track ? { ...inline, track } : inline);
    switch (child.type.name) {
      case 'data_pill':
        put({ type: 'data_pill', reference: child.attrs.reference });
        break;
      case 'sparkline':
        put({ type: 'sparkline', ...toAst(child.attrs) });
        break;
      case 'citation':
        put(child.attrs.pages ? { type: 'citation', source: child.attrs.source, pages: child.attrs.pages } : { type: 'citation', source: child.attrs.source });
        break;
      case 'math_inline':
        put({ type: 'math', latex: child.attrs.latex });
        break;
      case 'cross_ref':
        put({ type: 'cross_ref', target: child.attrs.target });
        break;
      case 'footnote':
        put({ type: 'footnote', inlines: child.attrs.inlines, ...(child.attrs.endnote && { endnote: true }) });
        break;
      case 'line_break':
        put({ type: 'line_break' });
        break;
      default:
        break;
    }
  });
  return out;
}

function itemsTo(listNode) {
  const items = [];
  listNode.forEach((li) => {
    const item = { inlines: nodesToInlines(li.firstChild) };
    if (li.firstChild.attrs.track) item.track = li.firstChild.attrs.track;
    if (li.childCount > 1) item.children = itemsTo(li.child(1));
    items.push(item);
  });
  return items;
}

const STYLED = {
  paragraph: ({ style, align }) => ({ type: 'paragraph', style, align }),
  heading: ({ level, align }) => ({ type: 'heading', level, ...(align !== 'start' && { align }) }),
  list: ({ ordered, look }) => ({ type: 'list', ordered, ...(look && { look }) }),
};

/** How a paragraph, heading or list looks, as the AST keeps it with a
 * tracked change; null for any other block. */
export function blockLook({ type, attrs }) {
  const as = STYLED[type.name]?.(attrs);
  if (!as) return null;
  const format = cleanFormat(attrs.format);
  return { ...(attrs.dir !== 'auto' && { dir: attrs.dir }), ...(format && { format }), as };
}

export function nodeToBlock(node) {
  const a = node.attrs;
  const block = { id: a.id };
  if (a.dir && a.dir !== 'auto') block.dir = a.dir;
  if (a.lang) block.lang = a.lang;
  if (typeof a.span === 'boolean') block.span = a.span;
  if (a.format) block.format = a.format;
  if (a.sidebar) block.sidebar = a.sidebar;
  if (a.track) block.track = a.track;
  switch (node.type.name) {
    case 'paragraph':
      block.content = { type: 'paragraph', style: a.style, align: a.align, inlines: nodesToInlines(node) };
      break;
    case 'heading':
      block.content = { ...STYLED.heading(a), inlines: nodesToInlines(node) };
      break;
    case 'list':
      block.content = { ...STYLED.list(a), items: itemsTo(node) };
      break;
    case 'table_ref':
      block.content = { type: 'table', table: a.table, layout: a.layout };
      if (a.lines !== 'all') block.content.lines = a.lines;
      if (a.caption && a.caption.length) block.content.caption = a.caption;
      break;
    case 'chart_ref':
      block.content = { type: 'chart', chart: a.chart, width: a.width };
      if (a.place !== 'center') block.content.place = a.place;
      if (a.wrap) block.content.wrap = true;
      if (a.caption && a.caption.length) block.content.caption = a.caption;
      break;
    case 'equation':
      block.content = { type: 'equation', latex: a.latex };
      break;
    case 'image':
      block.content = { type: 'image', asset: a.asset, alt: a.alt };
      if (a.crop) block.content.crop = a.crop;
      if (a.rotate) block.content.rotate = a.rotate;
      if (a.border) block.content.border = a.border;
      if (a.width) block.content.width = a.width;
      if (a.place !== 'center') block.content.place = a.place;
      if (a.wrap) block.content.wrap = true;
      if (a.caption && a.caption.length) block.content.caption = a.caption;
      break;
    case 'page_break':
      block.content = { type: 'page_break' };
      break;
    case 'column_break':
      block.content = { type: 'column_break' };
      break;
    case 'index':
      block.content = { type: 'index' };
      break;
    case 'contents':
      block.content = { type: 'contents', list: a.list, ...(a.title !== null && { title: a.title }), ...(a.levels && { levels: a.levels }) };
      break;
    case 'bibliography':
      block.content = a.all ? { type: 'bibliography', all: true } : { type: 'bibliography' };
      break;
    default:
      block.content = { type: 'paragraph', inlines: [] };
  }
  return block;
}

// ---------- diff ----------

const sameColumns = (a, b) =>
  (a ?? null) === (b ?? null) || (!!a && !!b && a.count === b.count && a.gap_mm === b.gap_mm && !!a.line === !!b.line);

/** What Rust holds: sections in order, each with its blocks' ids and JSON. */
export function snapshot(pmDoc) {
  const sections = [];
  pmDoc.forEach((sec) => {
    const blocks = [];
    sec.forEach((b) => blocks.push({ id: b.attrs.id, node: b }));
    sections.push({ id: sec.attrs.id, master_page: sec.attrs.master_page, title: sec.attrs.title, columns: sec.attrs.columns, canvas: sec.attrs.canvas, node: sec, blocks });
  });
  return sections;
}

/** Whether `node` is `old` with only other spacing. */
const onlySpaced = (old, node) => Boolean(old) && old.type === node.type && 'format' in node.attrs && old.type.create({ ...old.attrs, format: node.attrs.format }, old.content).eq(node);

/**
 * Commands that turn `before` (what Rust holds) into `after`.
 * Unchanged blocks are skipped by node identity first, JSON second.
 */
export function diff(before, after) {
  const cmds = [];
  const oldBlocks = new Map();
  for (const s of before) for (const b of s.blocks) oldBlocks.set(b.id, b.node);
  const newIds = new Set();
  for (const s of after) for (const b of s.blocks) newIds.add(b.id);
  const newSectionIds = new Set(after.map((s) => s.id));

  // A simulation of Rust's document, kept in step with the commands.
  const sim = before.map((s) => ({ id: s.id, master_page: s.master_page, title: s.title, columns: s.columns ?? null, canvas: s.canvas ?? null, blocks: s.blocks.map((b) => b.id) }));

  // 1. Blocks that are gone.
  for (const s of sim) {
    for (const id of [...s.blocks]) {
      if (!newIds.has(id)) {
        cmds.push({ op: 'remove_block', block: id });
        s.blocks.splice(s.blocks.indexOf(id), 1);
      }
    }
  }
  // 2. Sections that are gone (their remaining blocks moved elsewhere first).
  // 3. Sections: insert new ones (empty), move, update.
  after.forEach((s, index) => {
    let at = sim.findIndex((x) => x.id === s.id);
    if (at === -1) {
      const section = { id: s.id, master_page: s.master_page, title: s.title ?? undefined, blocks: [] };
      if (s.columns) section.columns = s.columns;
      cmds.push({ op: 'insert_section', index, section });
      sim.splice(index, 0, { id: s.id, master_page: s.master_page, title: s.title, columns: s.columns ?? null, canvas: null, blocks: [] });
      at = index;
    } else if (at !== index) {
      cmds.push({ op: 'move_section', section: s.id, index });
      const [moved] = sim.splice(at, 1);
      sim.splice(index, 0, moved);
    }
    const cur = sim[index];
    if (cur.master_page !== s.master_page || (cur.title ?? null) !== (s.title ?? null)) {
      cmds.push({ op: 'update_section', section: s.id, master_page: s.master_page, title: s.title ?? null });
      cur.master_page = s.master_page;
      cur.title = s.title;
    }
    if (!sameColumns(cur.columns, s.columns)) {
      cmds.push({ op: 'set_section_columns', section: s.id, columns: s.columns ?? null });
      cur.columns = s.columns ?? null;
    }
  });
  // 4. Blocks: insert, move, replace.
  after.forEach((s) => {
    const target = sim.find((x) => x.id === s.id);
    s.blocks.forEach((b, i) => {
      const where = sim.find((x) => x.blocks.includes(b.id));
      if (!where) {
        cmds.push({ op: 'insert_block', section: s.id, index: i, block: nodeToBlock(b.node) });
        target.blocks.splice(i, 0, b.id);
        return;
      }
      if (where !== target || where.blocks.indexOf(b.id) !== i) {
        where.blocks.splice(where.blocks.indexOf(b.id), 1);
        // Rust's index is in the section as it is before the move.
        const idx = Math.min(i, target.blocks.length);
        cmds.push({ op: 'move_block', block: b.id, section: s.id, index: idx });
        target.blocks.splice(idx, 0, b.id);
      }
      const old = oldBlocks.get(b.id);
      if (old !== b.node && !(old && old.eq(b.node))) {
        cmds.push(onlySpaced(old, b.node) ? { op: 'set_block_format', block: b.id, format: b.node.attrs.format ?? {} } : { op: 'replace_block', block: nodeToBlock(b.node) });
      }
    });
  });
  // 5. Free-layout frames (Phase 14), after the blocks they show: Rust
  // checks them against the blocks when the whole transaction is in.
  after.forEach((s) => {
    const cur = sim.find((x) => x.id === s.id);
    if (JSON.stringify(cur.canvas ?? null) !== JSON.stringify(s.canvas ?? null)) {
      cmds.push({ op: 'set_canvas', section: s.id, canvas: s.canvas ?? null });
      cur.canvas = s.canvas ?? null;
    }
  });
  // 6. Remove sections that no longer exist (now empty).
  for (const s of [...sim]) {
    if (!newSectionIds.has(s.id)) {
      cmds.push({ op: 'remove_section', section: s.id });
      sim.splice(sim.indexOf(s), 1);
    }
  }
  return cmds;
}

export function collectPills(pmDoc) {
  const refs = new Set();
  pmDoc.descendants((n) => {
    if (n.type.name === 'data_pill') refs.add(n.attrs.reference);
    return true;
  });
  return [...refs];
}
