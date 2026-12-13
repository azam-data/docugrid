// Builds elements without parsing HTML strings: text always goes in as text.

/**
 * h('div', { class: 'x', onclick: fn, dataset: { a: 1 } }, 'text', child)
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

let toastTimer = 0;
export function toast(message, tone = 'info') {
  const box = $('toast-container');
  if (!box) return;
  const t = h('div', { class: `toast toast-${tone}`, role: 'status' }, message);
  box.appendChild(t);
  window.clearTimeout(toastTimer);
  window.setTimeout(() => t.remove(), tone === 'error' ? 7000 : 3500);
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
