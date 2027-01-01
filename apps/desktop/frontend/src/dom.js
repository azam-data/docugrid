// Builds elements without parsing HTML strings: text always goes in as text.

/**
 * h('div', { class: 'x', onclick: fn, dataset: { a: 1 }, style: { left: '2px' } }, 'text', child)
 * `style` is an object: the app's content policy blocks a style attribute.
 */
export function h(tag, attrs, ...children) {
  const el = document.createElement(tag);
  if (attrs) {
    for (const [key, value] of Object.entries(attrs)) {
      if (value === undefined || value === null || value === false) continue;
      if (key.startsWith('on') && typeof value === 'function') {
        el.addEventListener(key.slice(2), value);
      } else if (key === 'class') {
        el.className = value;
      } else if (key === 'dataset') {
        for (const [k, v] of Object.entries(value)) el.dataset[k] = String(v);
      } else if (key === 'style') {
        Object.assign(el.style, value);
      } else if (key === 'text') {
        el.textContent = String(value);
      } else if (value === true) {
        el.setAttribute(key, '');
      } else {
        el.setAttribute(key, String(value));
      }
    }
  }
  append(el, children);
  return el;
}

function append(el, children) {
  for (const child of children) {
    if (child === undefined || child === null || child === false) continue;
    if (Array.isArray(child)) append(el, child);
    else if (child instanceof Node) el.appendChild(child);
    else el.appendChild(document.createTextNode(String(child)));
  }
}

/** Replaces an element's children. */
export function fill(el, ...children) {
  el.replaceChildren();
  append(el, children);
  return el;
}

export function $(id) {
  return document.getElementById(id);
}

export function show(el, visible = true) {
  el.classList.toggle('hidden', !visible);
}

/** Shows a window of index.html, ready to type in or to confirm. */
export function openModal(id) {
  show($(id), true);
  const first = $(id).querySelector('input, button.btn-primary');
  if (first) first.focus();
}

export function closeModal(id) {
  show($(id), false);
}

/** SVG markup → object URL for an <img>; an <img> never runs scripts. */
export function svgUrl(svg) {
  return URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
}

export function base64Url(data, mime) {
  const bin = atob(data);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i += 1) bytes[i] = bin.charCodeAt(i);
  return URL.createObjectURL(new Blob([bytes], { type: mime }));
}

/** Bytes as base64, a piece at a time (a whole number of its groups). */
export function base64Of(bytes) {
  const parts = [];
  for (let i = 0; i < bytes.length; i += 24576) parts.push(btoa(String.fromCharCode(...bytes.subarray(i, i + 24576))));
  return parts.join('');
}

let toastTimer = 0;
export function toast(message, tone = 'info') {
  const box = $('toast-container');
  if (!box) return;
  const t = h('div', { class: `toast toast-${tone}`, role: 'status' }, message);
  box.appendChild(t);
  window.clearTimeout(toastTimer);
  // Errors, and what takes longer to read, stay longer.
  window.setTimeout(() => t.remove(), tone === 'error' || message?.length > 80 ? 7000 : 3500);
}

/**
 * Puts `text` in the text box `box` in place of what is from `start` to `end`, as if typed, so
 * that Ctrl+Z takes it back in one step (`setRangeText` can't be undone).
 */
export function typeOver(box, text, start, end) {
  if (box.value.slice(start, end) === text) return;
  box.focus();
  box.setSelectionRange(start, end);
  const done = document.execCommand?.(text ? 'insertText' : 'delete', false, text);
  if (!done) box.setRangeText(text, start, end, 'end');
}

/** Positions a floating popover next to a rectangle, inside the window. */
export function placeNear(pop, rect) {
  show(pop, true);
  const w = pop.offsetWidth;
  const hgt = pop.offsetHeight;
  let left = Math.min(rect.left, window.innerWidth - w - 8);
  let top = rect.bottom + 6;
  if (top + hgt > window.innerHeight - 8) top = Math.max(8, rect.top - hgt - 6);
  left = Math.max(8, left);
  pop.style.left = `${left}px`;
  pop.style.top = `${top}px`;
}

/** Shows the pop-up menu at (x, y). `items` are [label, run, title],
 * with run null for one that can't be used now; null adds a line and a
 * string a note.
 * `closed` runs when the menu goes: before the item chosen, or on Escape
 * or a click elsewhere. */
export function popMenu(items, x, y, label, closed = () => {}) {
  const menu = $('pop-menu');
  menu.setAttribute('aria-label', label);
  const item = ([text, run, title]) =>
    h(
      'button',
      {
        class: 'menu-item',
        type: 'button',
        role: 'menuitem',
        title: title || null,
        disabled: !run,
        onclick: () => {
          shut();
          run();
        },
      },
      text,
    );
  const line = (i) => (typeof i === 'string' ? h('p', { class: 'menu-note' }, i) : item(i));
  fill(menu, items.map((i) => (i ? line(i) : h('div', { class: 'menu-sep', role: 'separator' }))));
  menu.style.left = `${Math.min(x, window.innerWidth - 200)}px`;
  menu.style.top = `${Math.min(y, window.innerHeight - 240)}px`;
  show(menu, true);
  menu.querySelector('button:not(:disabled)')?.focus();
  const outside = (e) => {
    if (e.type === 'keydown' ? e.key === 'Escape' : !menu.contains(e.target)) shut();
  };
  const shut = () => {
    show(menu, false);
    document.removeEventListener('mousedown', outside, true);
    document.removeEventListener('keydown', outside, true);
    closed();
  };
  document.addEventListener('mousedown', outside, true);
  document.addEventListener('keydown', outside, true);
}

export function hideOnOutsideClick(pop, onHide) {
  const handler = (e) => {
    if (!pop.contains(e.target)) {
      show(pop, false);
      document.removeEventListener('mousedown', handler, true);
      if (onHide) onHide();
    }
  };
  window.setTimeout(() => document.addEventListener('mousedown', handler, true), 0);
}

export function randomHex(bytes) {
  const raw = new Uint8Array(bytes);
  crypto.getRandomValues(raw);
  return Array.from(raw, (b) => b.toString(16).padStart(2, '0')).join('');
}

export function columnLetter(n) {
  let s = '';
  let x = n;
  while (x > 0) {
    const r = (x - 1) % 26;
    s = String.fromCharCode(65 + r) + s;
    x = Math.floor((x - 1) / 26);
  }
  return s;
}

const SVG = 'http://www.w3.org/2000/svg';

/** An SVG element with `attrs` and `text`. */
export function svg(tag, attrs, text = '') {
  const el = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(attrs)) el.setAttribute(name, String(value));
  el.textContent = text;
  return el;
}

/** An empty drawing over a page `w` by `h`, in points. */
export const pageDrawing = (w, h) => svg('svg', { viewBox: `0 0 ${w} ${h}` });
