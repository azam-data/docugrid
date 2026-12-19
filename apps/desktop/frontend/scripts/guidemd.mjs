// The user guide's small Markdown dialect, turned into plain data that the
// Help panel draws with DOM calls (the UI never parses HTML).
//
// Blocks:  "## Heading", "### Heading", paragraphs, "- " lists, "1. " lists,
//          "> " tips, a line that is only "![alt](img/name.jpg)" (a picture),
//          and text to copy between two ``` lines (kept exactly as written).
// Inline:  **bold**, *italic*, `key or label`, [words](other-page.md).
// Anything else is kept as text, so a typo shows up instead of vanishing.

/** Splits one line of text into inline pieces. */
export function parseInline(text) {
  const out = [];
  const re = /\*\*([^*]+)\*\*|\*([^*]+)\*|`([^`]+)`|\[([^\]]+)\]\(([^)\s]+)\)/g;
  let last = 0;
  let m;
  while ((m = re.exec(text))) {
    if (m.index > last) out.push({ t: 'text', v: text.slice(last, m.index) });
    if (m[1] !== undefined) out.push({ t: 'bold', v: m[1] });
    else if (m[2] !== undefined) out.push({ t: 'italic', v: m[2] });
    else if (m[3] !== undefined) out.push({ t: 'code', v: m[3] });
    else out.push({ t: 'link', v: m[4], to: m[5] });
    last = re.lastIndex;
  }
  if (last < text.length) out.push({ t: 'text', v: text.slice(last) });
  return out;
}

const IMAGE = /^!\[([^\]]*)\]\((img\/[A-Za-z0-9_-]+\.(?:jpg|png))\)$/;

/**
 * Parses one page. The first line must be "# Title".
 * Returns { title, blocks }.
 */
export function parsePage(source, file = 'page') {
  const lines = source.replace(/\r\n/g, '\n').split('\n');
  const first = lines.shift() || '';
  if (!first.startsWith('# ')) throw new Error(`${file}: the first line must be "# Title"`);
  const title = first.slice(2).trim();
  const blocks = [];
  let para = [];
  let list = null;
  let tip = null;

  const flush = () => {
    if (para.length) blocks.push({ t: 'p', c: parseInline(para.join(' ')) });
    para = [];
    if (list) blocks.push(list);
    list = null;
    if (tip) blocks.push({ t: 'tip', c: parseInline(tip.join(' ')) });
    tip = null;
  };

  let code = null;
  for (const raw of lines) {
    if (code) {
      if (raw.trim() === '```') {
        blocks.push({ t: 'pre', v: code.join('\n') });
        code = null;
      } else code.push(raw.replace(/\s+$/, ''));
      continue;
    }
    if (raw.trim().startsWith('```')) {
      flush();
      code = [];
      continue;
    }
    const line = raw.trimEnd();
    if (!line.trim()) {
      flush();
      continue;
    }
    let m;
    if ((m = line.match(/^(#{2,3}) (.+)$/))) {
      flush();
      blocks.push({ t: m[1].length === 2 ? 'h2' : 'h3', c: parseInline(m[2].trim()) });
    } else if ((m = line.match(IMAGE))) {
      flush();
      blocks.push({ t: 'img', alt: m[1], src: m[2] });
    } else if (line.startsWith('![')) {
      throw new Error(`${file}: a picture must be ![alt](img/name.jpg) on its own line: ${line}`);
    } else if ((m = line.match(/^> ?(.*)$/))) {
      if (para.length || list) flush();
      tip = tip || [];
      tip.push(m[1]);
    } else if ((m = line.match(/^- (.+)$/))) {
      if (para.length || tip || (list && list.t !== 'ul')) flush();
      list = list || { t: 'ul', items: [] };
      list.items.push(parseInline(m[1]));
    } else if ((m = line.match(/^\d+\. (.+)$/))) {
      if (para.length || tip || (list && list.t !== 'ol')) flush();
      list = list || { t: 'ol', items: [] };
      list.items.push(parseInline(m[1]));
    } else if (list && /^ {2,}\S/.test(line)) {
      // A wrapped list item.
      const item = list.items[list.items.length - 1];
      item.push(...parseInline(` ${line.trim()}`));
    } else if (line.startsWith('#')) {
      throw new Error(`${file}: only ## and ### headings are allowed after the title: ${line}`);
    } else {
      if (list || tip) flush();
      para.push(line.trim());
    }
  }
  if (code) throw new Error(`${file}: a \`\`\` block is not closed`);
  flush();
  return { title, blocks };
}
