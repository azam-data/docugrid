// Pictures in a copy from Word (Phase 11). Word's HTML only names files in
// its own temporary folder, which DocuGrid never reads; the same copy's RTF
// holds the pictures themselves, as hex. This finds them, in order.
import { base64Of } from './dom.js';

const MAX_PICTURES = 100;

// Groups whose pictures are not in the copied text: a second copy for old
// readers, bullet pictures, headers and footers, shape backgrounds.
const SKIP = /^\{(?:\\\*)?\\(?:nonshppict|listpicture|header[lrf]?|footer[lrf]?|background|template|themedata|datastore|colorschememapping)\b/;

/** Pictures in RTF text, in order: `{ mime, base64 }`, or null for one in a
 * format DocuGrid can't show (Windows drawings: EMF, WMF). */
export function rtfPictures(rtf) {
  const text = String(rtf);
  const found = [];
  if (!text.startsWith('{\\rtf')) return found;
  let depth = 0;
  let skipFrom = 0; // the depth of the group being skipped, 0 for none
  const mark = /[{}\\]/g;
  for (let m = mark.exec(text); m && found.length < MAX_PICTURES; m = mark.exec(text)) {
    const at = m.index;
    if (m[0] === '\\') {
      mark.lastIndex = at + 2; // an escaped brace or backslash, or a word
      continue;
    }
    if (m[0] === '}') {
      if (depth === skipFrom) skipFrom = 0;
      depth -= 1;
      continue;
    }
    depth += 1;
    if (skipFrom) continue;
    const head = text.slice(at, at + 40);
    if (SKIP.test(head)) {
      skipFrom = depth;
    } else if (/^\{\\pict\b/.test(head)) {
      const end = groupEnd(text, at);
      found.push(readPicture(text.slice(at + 1, end)));
      depth -= 1;
      mark.lastIndex = end + 1;
    }
  }
  return found;
}

/** The index of the brace that closes the group opened at `at`. */
function groupEnd(text, at) {
  let depth = 0;
  const mark = /[{}\\]/g;
  mark.lastIndex = at;
  for (let m = mark.exec(text); m; m = mark.exec(text)) {
    if (m[0] === '\\') mark.lastIndex = m.index + 2;
    else depth += m[0] === '{' ? 1 : -1;
    if (depth === 0) return m.index;
  }
  return text.length;
}

function readPicture(group) {
  // The groups inside hold the picture's properties, not its bytes.
  let body = group;
  for (let before = null; before !== body; ) {
    before = body;
    body = body.replace(/\{[^{}]*\}/g, ' ');
  }
  const kind = /\\(pngblip|jpegblip)\b/.exec(body);
  if (!kind || /\\bin\d/.test(body)) return null;
  const hex = body.replace(/\\[a-z]+-?\d* ?/gi, '').replace(/\s+/g, '');
  if (hex.length < 16 || hex.length % 2 || /[^0-9a-f]/i.test(hex)) return null;
  return { mime: kind[1] === 'pngblip' ? 'image/png' : 'image/jpeg', base64: hexToBase64(hex) };
}

function hexToBase64(hex) {
  const bytes = new Uint8Array(hex.length / 2);
  for (let i = 0; i < bytes.length; i += 1) bytes[i] = parseInt(hex.substr(i * 2, 2), 16);
  return base64Of(bytes);
}
