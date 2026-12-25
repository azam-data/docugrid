// The look of pasted text (Phase 11): Word, Excel and web pages put it in
// style attributes and in a <style> sheet with one rule per class. Both are
// read here as plain text; only the few properties below are taken, their
// values are checked, and the browser never applies any of it.
import { cssSpacing } from './charactermodel.js';

const MAX_SHEET = 2_000_000; // characters of <style> text read
const MAX_RULES = 5000;

// The colour names Word, Excel and Outlook write.
const NAMES = {
  black: '#000000', white: '#ffffff', red: '#ff0000', lime: '#00ff00', blue: '#0000ff', yellow: '#ffff00',
  aqua: '#00ffff', cyan: '#00ffff', fuchsia: '#ff00ff', magenta: '#ff00ff', maroon: '#800000', green: '#008000',
  navy: '#000080', olive: '#808000', purple: '#800080', teal: '#008080', gray: '#808080', grey: '#808080',
  silver: '#c0c0c0', orange: '#ffa500', darkblue: '#00008b', darkcyan: '#008b8b', darkgreen: '#006400',
  darkmagenta: '#8b008b', darkred: '#8b0000', darkyellow: '#808000', darkgray: '#a9a9a9', lightgrey: '#d3d3d3',
  lightgray: '#d3d3d3',
};

const hex2 = (n) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, '0');

/** A CSS colour as #rrggbb; null when there is none to see (automatic,
 * see-through) or it is written some other way. */
export function cssColor(value) {
  const v = String(value).trim().toLowerCase();
  if (NAMES[v]) return NAMES[v];
  if (/^#[0-9a-f]{6}$/.test(v)) return v;
  if (/^#[0-9a-f]{3}$/.test(v)) return `#${v[1]}${v[1]}${v[2]}${v[2]}${v[3]}${v[3]}`;
  const m = /^rgba?\(\s*(\d{1,3})\s*[, ]\s*(\d{1,3})\s*[, ]\s*(\d{1,3})\s*(?:[,/]\s*([\d.]+)(%?)\s*)?\)$/.exec(v);
  if (!m || (m[4] !== undefined && Number(m[4]) === 0)) return null;
  return `#${hex2(+m[1])}${hex2(+m[2])}${hex2(+m[3])}`;
}

/** A font size in half points (22 = 11 pt), or null (a size relative to
 * something else, or out of range). */
export function halfPoints(value) {
  const m = /^([\d.]+)(pt|px)$/.exec(String(value).trim().toLowerCase());
  if (!m) return null;
  const n = Math.round(Number(m[1]) * (m[2] === 'px' ? 0.75 : 1) * 2);
  return n >= 2 && n <= 1638 ? n : null;
}

/** Declarations (`a: b; c: d`) as [name, value] pairs, names in lower case. */
function declarations(text) {
  return String(text)
    .split(';')
    .map((d) => {
      const at = d.indexOf(':');
      return at < 0 ? null : [d.slice(0, at).trim().toLowerCase(), d.slice(at + 1).replace(/!important/i, '').trim()];
    })
    .filter(Boolean);
}

/** One border of a cell (`.5pt solid windowtext`, in any order) as Calc keeps
 * it; null for no line. */
function edgeOf(value) {
  const words = value.split(/\s+(?![^(]*\))/);
  const drawn = words.find((w) => ['solid', 'dashed', 'dotted', 'double'].includes(w));
  if (!drawn) return null;
  let style = drawn;
  if (drawn === 'solid') {
    const m = words.map((w) => /^([\d.]+)(pt|px)$/.exec(w)).find(Boolean);
    const pt = m ? Number(m[1]) * (m[2] === 'px' ? 0.75 : 1) : 1;
    if (pt === 0) return null;
    style = pt <= 1 ? 'thin' : pt <= 1.5 ? 'medium' : 'thick';
  }
  const color = words.map(cssColor).find(Boolean);
  return color && color !== '#000000' ? { style, color } : { style };
}

const EDGES = { border: ['top', 'right', 'bottom', 'left'], 'border-top': ['top'], 'border-right': ['right'], 'border-bottom': ['bottom'], 'border-left': ['left'] };

/** Puts what `text` (declarations) sets into `look`, in order. A look's
 * keys: bold, italic, underline, strike, script, smallCaps, spacing, color, highlight, font, size
 * (half points), valign (top, middle, bottom), edges (a cell's borders), align (start, center, end, justify, left, right), hidden,
 * list (Word's `mso-list`). A null value takes back an inherited one. */
export function applyStyle(look, text) {
  for (const [name, value] of declarations(text)) {
    const v = value.toLowerCase();
    if (v === 'inherit') continue;
    switch (name) {
      case 'font-weight':
        look.bold = v === 'bold' || v === 'bolder' || Number(v) >= 600;
        break;
      case 'font-style':
        look.italic = v === 'italic' || v === 'oblique';
        break;
      case 'text-decoration':
      case 'text-decoration-line':
        // Lines add up down the tree in CSS; "none" is a plain start (links).
        if (/\bunderline\b/.test(v)) look.underline = true;
        else if (v === 'none') look.underline = false;
        if (/\bline-through\b/.test(v)) look.strike = true;
        break;
      case 'color':
        look.color = cssColor(v);
        break;
      case 'background':
      case 'background-color':
      case 'mso-highlight': {
        const c = cssColor(name === 'background' ? v.split(/\s+(?![^(]*\))/)[0] : v);
        if (c || name === 'mso-highlight') look.highlight = c;
        break;
      }
      case 'font-family': {
        const font = value.split(',')[0].replace(/["']/g, '').trim();
        look.font = /^[A-Za-z0-9 ]{1,64}$/.test(font) ? font : null;
        break;
      }
      case 'font-size':
        look.size = halfPoints(v);
        break;
      case 'vertical-align':
        if (v === 'super' || v === 'sub') look.script = v;
        else if (v === 'baseline') look.script = null;
        else if (['top', 'middle', 'bottom'].includes(v)) look.valign = v;
        break;
      case 'font-variant':
      case 'font-variant-caps':
        look.smallCaps = /\bsmall-caps\b/.test(v);
        break;
      case 'letter-spacing':
        look.spacing = cssSpacing(v);
        break;
      case 'text-align':
        look.align = ['start', 'center', 'end', 'justify', 'left', 'right'].includes(v) ? v : null;
        break;
      case 'border':
      case 'border-top':
      case 'border-right':
      case 'border-bottom':
      case 'border-left': {
        const edge = edgeOf(v);
        look.edges = { ...look.edges };
        for (const side of EDGES[name]) look.edges[side] = edge;
        break;
      }
      case 'display':
        if (v === 'none') look.hidden = true;
        break;
      case 'mso-hide':
        if (v === 'all') look.hidden = true;
        break;
      case 'mso-list':
        look.list = value;
        break;
      default:
    }
  }
  return look;
}

/** The rules of `<style>` text for a tag, a class or a tag with a class
 * (`td`, `.xl65`, `p.MsoNormal`), as a Map from selector to declarations.
 * Every other selector and every @-rule is left out. */
export function readSheet(text) {
  const rules = new Map();
  const css = String(text)
    .slice(0, MAX_SHEET)
    .replace(/<!--|-->/g, ' ')
    .replace(/\/\*[^]*?\*\//g, ' ')
    // @page, @font-face, @list …, and @media with the rules inside it.
    .replace(/@[^{};]*(?:;|\{[^{}]*(?:\{[^{}]*\}[^{}]*)*\})/g, ' ');
  const rule = /([^{}]+)\{([^{}]*)\}/g;
  for (let m = rule.exec(css); m && rules.size < MAX_RULES; m = rule.exec(css)) {
    for (const raw of m[1].split(',')) {
      const sel = raw.trim();
      if (!/^(?:[a-z][a-z0-9]*)?(?:\.[A-Za-z0-9_-]+)?$/i.test(sel) || !sel) continue;
      const [tag, cls] = sel.split('.');
      const key = cls ? `${tag.toLowerCase()}.${cls}` : tag.toLowerCase();
      rules.set(key, `${rules.get(key) || ''};${m[2]}`);
    }
  }
  return rules;
}

/** Puts the look an element's own rules and style attribute give it into
 * `look`: its tag's rule, its classes', then the attribute. */
export function applyElement(look, el, sheet) {
  const tag = el.localName;
  const classes = (el.getAttribute('class') || '').split(/\s+/).filter(Boolean).slice(0, 8);
  for (const key of [tag, ...classes.map((c) => `.${c}`), ...classes.map((c) => `${tag}.${c}`)]) {
    const rule = sheet.get(key);
    if (rule) applyStyle(look, rule);
  }
  const own = el.getAttribute('style');
  if (own) applyStyle(look, own);
  return look;
}
