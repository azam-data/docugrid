// The SQL editor (part 4b-7): a plain textarea with coloured text drawn
// behind it, line numbers beside it, a suggestion strip under it, and keys
// for completion. The text stays in the textarea, so typing, undo and paste
// work as usual. Lines do not wrap, so each number stands for one line.
import { h, fill } from './dom.js';
import { classify, errorPosition, offsetOf, suggest } from './sqltext.js';

/**
 * Wraps `box` (a textarea already given its id) in the editor and returns
 * { el, strip, refresh, showError, clearError }.
 * `ctx()` gives { tables, columns, functions } for completion and colours,
 * and may add `keywords` (in place of SQL's) and `always` (columns offered
 * whatever the text names);
 * `wantColumns(text)` is called after typing so columns can be looked up.
 */
export function sqlEditor(box, ctx, wantColumns = () => {}) {
  box.classList.add('sql-input');
  box.setAttribute('autocomplete', 'off');
  box.setAttribute('aria-autocomplete', 'list');
  box.setAttribute('aria-controls', 'dd-sql-complete');
  box.setAttribute('wrap', 'off');
  const paint = h('pre', { class: 'sql-hl', 'aria-hidden': 'true' });
  const gutter = h('pre', { class: 'sql-gutter', 'aria-hidden': 'true' });
  const el = h('div', { class: 'sql-editor' }, gutter, paint, box);
  const strip = h('div', { id: 'dd-sql-complete', class: 'sql-complete', role: 'listbox', 'aria-label': 'Suggestions' });
  const hint = 'Suggestions show here as you type. Tab picks one; Ctrl+Space asks for them.';
  let errorAt = null;
  let list = { start: 0, items: [] };
  let chosen = 0;
  let moved = false;

  const draw = () => {
    const c = ctx();
    const names = new Set(c.tables.map((t) => t.name.toLowerCase()));
    const fns = new Set(c.functions.map((f) => f.toLowerCase()));
    const kws = c.keywords ? new Set(c.keywords.map((k) => k.toLowerCase())) : undefined;
    const parts = classify(box.value, names, fns, kws).map((t) => {
      const end = t.start + t.text.length;
      const bad = errorAt !== null && t.kind !== 'ws' && t.start <= errorAt && errorAt < Math.max(end, t.start + 1);
      const cls = [t.cls ? `sq-${t.cls}` : '', bad ? 'sq-err' : ''].filter(Boolean).join(' ');
      return cls ? h('span', { class: cls }, t.text) : t.text;
    });
    // A trailing new line needs something after it to take up its line.
    fill(paint, parts, box.value.endsWith('\n') || !box.value ? ' ' : null);
    const lines = box.value.split('\n').length;
    const errLine = errorAt === null ? 0 : box.value.slice(0, errorAt).split('\n').length;
    const numbers = [];
    for (let n = 1; n <= lines; n += 1) {
      numbers.push(n === errLine ? h('span', { class: 'sq-err-line' }, String(n)) : String(n), '\n');
    }
    fill(gutter, numbers);
    sync();
  };

  const sync = () => {
    paint.scrollTop = box.scrollTop;
    paint.scrollLeft = box.scrollLeft;
    gutter.scrollTop = box.scrollTop;
  };

  const close = () => {
    list = { start: 0, items: [] };
    moved = false;
    box.removeAttribute('aria-activedescendant');
    fill(strip, h('span', { class: 'muted' }, hint));
  };

  const accept = (k = chosen) => {
    const item = list.items[k];
    if (!item) return;
    const pos = box.selectionStart;
    const word = /^[A-Za-z_][A-Za-z0-9_]*$/.test(item.label) ? item.label : `"${item.label.replaceAll('"', '""')}"`;
    const tail = item.kind === 'function' ? '(' : '';
    box.setRangeText(word + tail, list.start, pos, 'end');
    close();
    draw();
    box.focus();
    wantColumns(box.value);
  };

  const show = (force = false) => {
    if (box.selectionStart !== box.selectionEnd) {
      close();
      return;
    }
    list = suggest(box.value, box.selectionStart, ctx(), 12, force);
    chosen = 0;
    moved = false;
    if (!list.items.length) {
      close();
      if (force) fill(strip, h('span', { class: 'muted' }, 'No suggestions here.'));
      return;
    }
    fill(
      strip,
      list.items.map((item, k) =>
        h(
          'button',
          {
            id: `dd-sql-opt-${k}`,
            type: 'button',
            role: 'option',
            tabindex: '-1',
            class: `sql-opt sq-${item.kind}${k === chosen ? ' on' : ''}`,
            'aria-selected': k === chosen ? 'true' : 'false',
            title: item.kind,
            // Keep the caret in the editor while a suggestion is clicked.
            onmousedown: (e) => e.preventDefault(),
            onclick: () => accept(k),
          },
          item.label,
        ),
      ),
    );
    box.setAttribute('aria-activedescendant', 'dd-sql-opt-0');
  };

  const choose = (k) => {
    const n = list.items.length;
    chosen = (k + n) % n;
    moved = true;
    [...strip.children].forEach((b, j) => {
      b.classList.toggle('on', j === chosen);
      b.setAttribute('aria-selected', j === chosen ? 'true' : 'false');
    });
    strip.children[chosen]?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
    box.setAttribute('aria-activedescendant', `dd-sql-opt-${chosen}`);
  };

  let timer = null;
  box.addEventListener('input', (e) => {
    errorAt = null;
    draw();
    // Suggest while a word is typed, not on paste or delete.
    if (e.inputType === 'insertText' || e.inputType === 'insertCompositionText') show();
    else close();
    clearTimeout(timer);
    timer = setTimeout(() => wantColumns(box.value), 400);
  });
  box.addEventListener('scroll', sync);
  // Close the suggestions a moment after the editor loses focus (so a click
  // on one still lands), unless the editor has its focus back by then: a
  // late close would shut suggestions opened after the user came back.
  let blurTimer = null;
  box.addEventListener('blur', () => {
    clearTimeout(blurTimer);
    blurTimer = setTimeout(() => {
      if (document.activeElement !== box) close();
    }, 150);
  });
  box.addEventListener('focus', () => clearTimeout(blurTimer));
  box.addEventListener('keydown', (e) => {
    const open = list.items.length > 0;
    if (e.key === ' ' && e.ctrlKey) {
      e.preventDefault();
      show(true);
    } else if (open && e.key === 'Tab' && !e.shiftKey) {
      e.preventDefault();
      accept();
    } else if (open && e.key === 'Enter' && moved && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      accept();
    } else if (open && (e.key === 'ArrowDown' || e.key === 'ArrowUp') && !e.ctrlKey) {
      e.preventDefault();
      choose(chosen + (e.key === 'ArrowDown' ? 1 : -1));
    } else if (open && e.key === 'Escape') {
      // Close the suggestions, not the dialog.
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (open && (e.key === 'ArrowLeft' || e.key === 'ArrowRight' || e.key === 'Home' || e.key === 'End')) {
      close();
    }
  });

  close();
  draw();
  return {
    el,
    strip,
    refresh: draw,
    close,
    /** Marks where an error message points, if it says, and puts the caret there. */
    showError(message, base = 0) {
      const at = errorPosition(message);
      if (!at) return false;
      errorAt = base + offsetOf(box.value.slice(base), at);
      draw();
      box.focus();
      box.setSelectionRange(errorAt, errorAt);
      return true;
    },
    clearError() {
      errorAt = null;
      draw();
    },
  };
}
