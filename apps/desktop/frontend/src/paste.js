// Paste safety (Phase 4 exit gate): whatever is pasted is reduced to plain
// structure before the editor sees it. Scripts, styles, frames, forms,
// images (including 1×1 tracking pixels), SVG, event handlers and unsafe
// links never reach the document, and nothing is fetched: parsing happens
// in an inert document that loads no resources and runs no scripts.
import { Slice, Fragment } from 'prosemirror-model';
import { isSafeLink } from './schema.js';

// Dropped together with everything inside them.
const DROP = new Set([
  'script', 'style', 'link', 'meta', 'base', 'title', 'head', 'template', 'noscript',
  'iframe', 'frame', 'frameset', 'object', 'embed', 'applet', 'param',
  'img', 'picture', 'source', 'video', 'audio', 'track', 'canvas', 'map', 'area',
  'svg', 'math', 'form', 'input', 'button', 'select', 'option', 'textarea',
  'dialog', 'portal', 'xml', 'slot',
]);

// Kept (without attributes, except a checked href on <a>).
const KEEP = new Set([
  'p', 'br', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'ul', 'ol', 'li', 'blockquote', 'pre',
  'b', 'strong', 'i', 'em', 'u', 'ins', 's', 'strike', 'del', 'a',
]);

// Turned into paragraphs.
const AS_PARAGRAPH = new Set(['div', 'section', 'article', 'header', 'footer', 'aside', 'main', 'nav', 'figure', 'figcaption', 'tr', 'dt', 'dd', 'caption', 'address']);

// DocuGrid's own embeds and pills (copied inside the editor). They carry
// data attributes only; the editor validates them again when parsing.
const OWN = [
  ['div', 'data-kind', ['data-kind', 'data-json']],
  ['span', 'data-ref', ['class', 'data-ref']],
  ['span', 'data-latex', ['class', 'data-latex']],
  ['span', 'data-target', ['class', 'data-target']],
];

function ownElement(node, doc) {
  for (const [tag, marker, attrs] of OWN) {
    if (node.localName !== tag || !node.hasAttribute(marker)) continue;
    const el = doc.createElement(tag);
    for (const a of attrs) {
      const v = node.getAttribute(a);
      if (v !== null) el.setAttribute(a, a === 'class' ? v.split(/\s+/).filter((c) => /^[a-z-]+$/.test(c)).join(' ') : v);
    }
    el.appendChild(doc.createTextNode(node.textContent || ''));
    return el;
  }
  return null;
}

function clean(src, out, doc) {
  for (const node of Array.from(src.childNodes)) {
    if (node.nodeType === 3) {
      out.appendChild(doc.createTextNode(node.nodeValue));
      continue;
    }
    if (node.nodeType !== 1) continue; // comments, processing instructions
    const tag = node.localName;
    if (DROP.has(tag)) continue;
    const own = ownElement(node, doc);
    if (own) {
      out.appendChild(own);
      continue;
    }
    if (KEEP.has(tag)) {
      const el = doc.createElement(tag);
      if (tag === 'a') {
        const href = node.getAttribute('href');
        if (!isSafeLink(href) || href.startsWith('#')) {
          clean(node, out, doc); // keep the text, drop the link
          continue;
        }
        el.setAttribute('href', href);
      }
      clean(node, el, doc);
      out.appendChild(el);
    } else if (AS_PARAGRAPH.has(tag)) {
      const p = doc.createElement('p');
      clean(node, p, doc);
      out.appendChild(p);
    } else if (tag === 'td' || tag === 'th') {
      clean(node, out, doc);
      out.appendChild(doc.createTextNode('\t'));
    } else {
      clean(node, out, doc); // span, font, table, tbody, … : keep the text
    }
  }
}

/** Returns a clean HTML string for the editor's own (inert) parser. */
export function sanitizeHtml(html) {
  const parsed = new DOMParser().parseFromString(String(html), 'text/html');
  const target = document.implementation.createHTMLDocument('');
  const wrap = target.createElement('div');
  clean(parsed.body, wrap, target);
  return new XMLSerializer().serializeToString(wrap);
}

/** Second pass on the parsed slice: drop anything unsafe that slipped by. */
export function sanitizeSlice(slice, schema) {
  const fix = (fragment) => {
    const nodes = [];
    fragment.forEach((node) => {
      let n = node;
      if (n.isText) {
        const marks = n.marks.filter((m) => m.type !== schema.marks.link || isSafeLink(m.attrs.href));
        n = n.mark(marks);
      } else if (n.content.size) {
        n = n.copy(fix(n.content));
      }
      // Pasted blocks get fresh ids.
      if (n.type.spec.attrs && 'id' in n.type.spec.attrs && n.type.name !== 'section') {
        n = n.type.create({ ...n.attrs, id: null }, n.content, n.marks);
      }
      nodes.push(n);
    });
    return Fragment.from(nodes);
  };
  return new Slice(fix(slice.content), slice.openStart, slice.openEnd);
}
