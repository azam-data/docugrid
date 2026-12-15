// The document outline (left panel; View > Outline shows or hides it): each
// section with its blocks in order, headings indented by level. Sections and
// headings fold. A row selects its block; its buttons move it up or down
// (a heading takes its content along), copy it or delete it. Rows can be
// dragged onto another row (to go before it) or onto a section (to go to its
// start). Every change is an ordinary edit, so Undo puts it back.
import { $, h, fill } from './dom.js';
import { store, on } from './store.js';
import { call } from './ipc.js';
import { blockMoves, outlineData } from './editor.js';

const ICONS = { heading: 'H', paragraph: '¶', list: '•', table: '▦', chart: '▥', equation: '∑', image: '▣', break: '⤓', other: '·' };

const ol = {
  folded: new Set(), // section and heading IDs
  active: { section: null, block: null },
  timer: 0,
  dragging: null,
  chartsLoaded: false,
};

store.chartNames = new Map();

function visible() {
  const panel = $('doc-outline');
  return panel && !panel.classList.contains('hidden') && store.workspace === 'document';
}

function schedule(delay = 120) {
  window.clearTimeout(ol.timer);
  ol.timer = window.setTimeout(render, delay);
}

async function loadChartNames() {
  ol.chartsLoaded = true;
  const r = await call('chart_list');
  if (r.kind !== 'chart_list') return;
  store.chartNames = new Map(r.charts.map((c) => [c.id, c.name || c.title || c.id]));
  schedule(0);
}

function actionButton(label, text, run) {
  return h(
    'button',
    {
      class: 'ol-act',
      type: 'button',
      title: label,
      'aria-label': label,
      tabindex: '-1',
      onclick: (e) => {
        e.stopPropagation();
        run();
      },
    },
    text,
  );
}

function dropTarget(el, target) {
  el.addEventListener('dragover', (e) => {
    if (!ol.dragging || ol.dragging === target.beforeId) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'move';
    el.classList.add('ol-drop');
  });
  el.addEventListener('dragleave', () => el.classList.remove('ol-drop'));
  el.addEventListener('drop', (e) => {
    e.preventDefault();
    el.classList.remove('ol-drop');
    const id = ol.dragging;
    ol.dragging = null;
    if (id) blockMoves.moveTo(id, target);
  });
}

function blockRow(b, depth, hasChildren) {
  const folded = ol.folded.has(b.id);
  const row = h(
    'div',
    {
      class: `ol-row ol-block ol-${b.kind}${b.id === ol.active.block ? ' active' : ''}`,
      role: 'treeitem',
      tabindex: b.id === ol.active.block ? '0' : '-1',
      'aria-level': String(depth + 2),
      'aria-selected': String(b.id === ol.active.block),
      'aria-expanded': hasChildren ? String(!folded) : null,
      draggable: 'true',
      dataset: { block: b.id },
      title: 'Click to go there. Drag to move. Alt+Shift+Up or Down moves it too.',
      onclick: () => blockMoves.select(b.id),
      ondragstart: (e) => {
        ol.dragging = b.id;
        e.dataTransfer.effectAllowed = 'move';
        e.dataTransfer.setData('text/plain', '');
      },
      ondragend: () => {
        ol.dragging = null;
      },
    },
    hasChildren
      ? h(
          'button',
          {
            class: 'ol-fold',
            type: 'button',
            tabindex: '-1',
            'aria-label': folded ? 'Show what is under this heading' : 'Fold what is under this heading',
            onclick: (e) => {
              e.stopPropagation();
              toggle(b.id);
            },
          },
          folded ? '▸' : '▾',
        )
      : h('span', { class: 'ol-fold-space' }),
    h('span', { class: 'ol-icon', 'aria-hidden': 'true' }, b.kind === 'heading' ? `H${b.level}` : ICONS[b.kind] || '·'),
    h('span', { class: 'ol-label' }, b.label),
    h(
      'span',
      { class: 'ol-actions' },
      actionButton('Move up', '↑', () => blockMoves.step(b.id, -1)),
      actionButton('Move down', '↓', () => blockMoves.step(b.id, 1)),
      actionButton('Duplicate', '⧉', () => blockMoves.duplicate(b.id)),
      actionButton('Delete', '✕', () => blockMoves.remove(b.id)),
    ),
  );
  row.style.paddingLeft = `${4 + depth * 12}px`;
  dropTarget(row, { beforeId: b.id });
  return row;
}

function sectionRow(s) {
  const folded = ol.folded.has(s.id);
  const row = h(
    'div',
    {
      class: `ol-row ol-section section-card${s.id === ol.active.section ? ' active' : ''}`,
      role: 'treeitem',
      tabindex: '-1',
      'aria-level': '1',
      'aria-expanded': String(!folded),
      dataset: { section: s.id },
      title: 'Drop a block here to move it to the start of this section',
      onclick: () => s.blocks.length && blockMoves.select(s.blocks[0].id),
    },
    h(
      'button',
      {
        class: 'ol-fold',
        type: 'button',
        tabindex: '-1',
        'aria-label': folded ? 'Show this section' : 'Fold this section',
        onclick: (e) => {
          e.stopPropagation();
          toggle(s.id);
        },
      },
      folded ? '▸' : '▾',
    ),
    h('span', { class: 'ol-section-text' }, h('span', { class: 'section-card-title' }, s.title), h('span', { class: 'section-card-meta' }, `${s.master} · ${s.blocks.length} block${s.blocks.length === 1 ? '' : 's'}`)),
  );
  dropTarget(row, { sectionId: s.id });
  return row;
}

function render() {
  if (!visible()) return;
  const data = outlineData();
  if (!ol.chartsLoaded && data.some((s) => s.blocks.some((b) => b.kind === 'chart'))) loadChartNames();
  const rows = [];
  for (const s of data) {
    rows.push(sectionRow(s));
    if (ol.folded.has(s.id)) continue;
    // Headings above this block, innermost last: [{ level, folded }].
    const stack = [];
    for (let i = 0; i < s.blocks.length; i += 1) {
      const b = s.blocks[i];
      if (b.kind === 'heading') while (stack.length && stack[stack.length - 1].level >= b.level) stack.pop();
      if (stack.some((x) => x.folded)) {
        if (b.kind === 'heading') stack.push({ level: b.level, folded: ol.folded.has(b.id) });
        continue;
      }
      const depth = stack.length;
      let hasChildren = false;
      if (b.kind === 'heading') {
        const next = s.blocks[i + 1];
        hasChildren = Boolean(next && !(next.kind === 'heading' && next.level <= b.level));
      }
      rows.push(blockRow(b, depth, hasChildren));
      if (b.kind === 'heading') stack.push({ level: b.level, folded: ol.folded.has(b.id) });
    }
  }
  fill($('section-list'), rows);
  $('outline-count').textContent = `${data.reduce((n, s) => n + s.blocks.length, 0)} blocks`;
}

function toggle(id) {
  if (ol.folded.has(id)) ol.folded.delete(id);
  else ol.folded.add(id);
  schedule(0);
}

function foldAll(fold) {
  ol.folded.clear();
  if (fold) {
    for (const s of outlineData()) {
      for (const b of s.blocks) if (b.kind === 'heading') ol.folded.add(b.id);
    }
  }
  schedule(0);
}

function setActive({ section, block }) {
  ol.active = { section, block };
  const list = $('section-list');
  if (!list) return;
  for (const el of list.querySelectorAll('.ol-row.active')) {
    el.classList.remove('active');
    el.setAttribute('aria-selected', 'false');
    if (el.classList.contains('ol-block')) el.tabIndex = -1;
  }
  const sec = list.querySelector(`.ol-section[data-section="${CSS.escape(section || '')}"]`);
  if (sec) sec.classList.add('active');
  const row = block && list.querySelector(`.ol-block[data-block="${CSS.escape(block)}"]`);
  if (row) {
    row.classList.add('active');
    row.setAttribute('aria-selected', 'true');
    row.tabIndex = 0;
    row.scrollIntoView({ block: 'nearest' });
  }
}

// Keyboard in the tree: Up and Down go between rows, Enter goes to the
// block, Alt+Shift+Up and Down move it, Left and Right fold and unfold,
// Delete removes it.
function onKey(e) {
  const row = e.target.closest && e.target.closest('.ol-row');
  if (!row) return;
  const rows = [...$('section-list').querySelectorAll('.ol-row')];
  const i = rows.indexOf(row);
  const id = row.dataset.block;
  const focus = (el) => {
    if (!el) return;
    for (const r of rows) r.tabIndex = -1;
    el.tabIndex = 0;
    el.focus();
  };
  if (e.altKey && e.shiftKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown') && id) {
    e.preventDefault();
    if (blockMoves.step(id, e.key === 'ArrowUp' ? -1 : 1)) {
      window.setTimeout(() => focus($('section-list').querySelector(`.ol-block[data-block="${CSS.escape(id)}"]`)), 200);
    }
  } else if (e.key === 'ArrowDown') {
    e.preventDefault();
    focus(rows[i + 1]);
  } else if (e.key === 'ArrowUp') {
    e.preventDefault();
    focus(rows[i - 1]);
  } else if (e.key === 'Enter') {
    e.preventDefault();
    row.click();
  } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
    const key = id || row.dataset.section;
    if (row.getAttribute('aria-expanded') === null) return;
    const folded = ol.folded.has(key);
    if ((e.key === 'ArrowLeft') !== folded) {
      e.preventDefault();
      toggle(key);
    }
  } else if (e.key === 'Delete' && id) {
    e.preventDefault();
    blockMoves.remove(id);
  }
}

export function initOutline() {
  on('outline-changed', () => schedule());
  on('outline-active', setActive);
  on('workspace', (name) => name === 'document' && schedule(0));
  on('charts-changed', () => {
    ol.chartsLoaded = false;
    schedule();
  });
  on('document-loaded', () => {
    ol.folded.clear();
    ol.chartsLoaded = false;
    schedule(0);
  });
  $('section-list').addEventListener('keydown', onKey);
  $('btn-outline-fold').addEventListener('click', () => foldAll(true));
  $('btn-outline-unfold').addEventListener('click', () => foldAll(false));
  // Shown again (View > Outline): draw it.
  new MutationObserver(() => visible() && schedule(0)).observe($('doc-outline'), { attributes: true, attributeFilter: ['class'] });
}
