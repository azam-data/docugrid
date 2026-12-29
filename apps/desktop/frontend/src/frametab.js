// The ribbon's Frame tab (Phase 14), there while a free-layout page is in
// use: what to draw next, and the place, size, look and layer of the frame
// in use. All of it goes through `frames` (`canvasedit.js`).
import { $, h, fill, hideOnOutsideClick, placeNear, popMenu, show, toast } from './dom.js';
import { emit, on } from './store.js';
import { colorPanel } from './colorpicker.js';
import { frames } from './canvasedit.js';
import { focusDocument } from './pageedit.js';
import { showLists } from './framelists.js';
import { KINDS, MIN_SIDE } from './canvasmodel.js';
import { fromMm, limitsText, toMm, unitName } from './unitsmodel.js';
import { windowUnit } from './units.js';

/** Limits as in canvas.rs, in mm. */
const LIMITS = { x: [-200, 2000], y: [-200, 2000], w: [MIN_SIDE / 10, 2000], h: [MIN_SIDE / 10, 2000], inset: [0, 20] };
const THICKEST = 50;

// ---------------------------------------------------------------- colours

/** The colour panel at `anchor`; the report has the keyboard again once
 * `pick(color)` has run. */
export function pickColor(anchor, title, current, noneLabel, pick) {
  const pop = $('popover-color');
  fill(
    pop,
    h('div', { class: 'panel-label' }, title),
    colorPanel({
      current: current || '',
      noneLabel,
      pick: (color) => {
        show(pop, false);
        pick(color);
        focusDocument();
      },
    }),
  );
  placeNear(pop, anchor.getBoundingClientRect());
  hideOnOutsideClick(pop);
}

/** A press of a button for the frame in use: `run(event, now)`. */
const withFrame = (run) => (e) => {
  const now = frames.now();
  if (now?.frame) run(e, now);
};

const setFill = withFrame((e, { frame }) => {
  pickColor(e.currentTarget, 'Fill', frame.fill, 'No fill', (color) => frames.change((f) => ({ ...f, fill: color }), 'Frame fill'));
});

const setLine = withFrame((e, { frame, kind }) => {
  const width = frame.line?.width || 5;
  // A line without its colour would be drawn in black.
  pickColor(e.currentTarget, 'Line', frame.line?.color, kind === 'line' ? '' : 'No line', (color) => frames.change((f) => ({ ...f, line: color ? { color, width } : null }), 'Frame line'));
});

// ---------------------------------------------------------------- the tab

const tool = (kind, icon, tip) => ({
  id: `frame-draw-${kind}`,
  label: KINDS[kind].label,
  icon,
  tip: `${tip} Drag on the page, or click for a usual size; Alt places it freely, Shift keeps it square.`,
  run: () => frames.setTool(frames.tool() === kind ? null : kind),
});

const layer = (where, label, icon, tip) => ({ id: `frame-layer-${where}`, label, icon, tip, run: () => frames.layer(where) });

/** The tab, for the Document panel in `ribbon.js`. */
export const frameTab = {
  id: 'frame',
  label: 'Frame',
  key: 'F',
  context: 'frame',
  groups: [
    {
      name: 'Draw',
      pri: 6,
      items: [
        tool('text', 'T', 'A frame for text.'),
        tool('image', '▣', 'A picture from a file.'),
        tool('chart', '▥', 'A chart.'),
        tool('rectangle', '▬', 'A rectangle.'),
        tool('rounded_rectangle', '▢', 'A rectangle with round corners.'),
        tool('ellipse', '◯', 'An ellipse, or with Shift a circle.'),
        tool('line', '╱', 'A line; with Shift level or upright.'),
      ],
    },
    { name: 'Place and size', pri: 4, rows: [['frame-x-box', 'frame-w-box'], ['frame-y-box', 'frame-h-box']] },
    { name: 'Look', pri: 5, rows: [['frame-fill', 'frame-line'], ['frame-line-width-box', 'frame-inset-box']] },
    {
      name: 'Linked text',
      pri: 4,
      items: [
        { id: 'frame-link', label: 'Link', icon: '🔗', also: 'chain thread text flow continue next frame', tip: 'Let the text go on in another frame: press, then click that frame or drag a new one', run: () => (frames.tool() === 'link' ? frames.setTool(null) : frames.link()) },
        { id: 'frame-unlink', label: 'Unlink', icon: '⛓', also: 'break chain thread text flow', tip: 'End the text before this frame (or after it, for the first one). All of the text stays in the frames before', run: frames.unlink },
      ],
    },
    {
      name: 'Layers',
      pri: 3,
      items: [
        layer('front', 'To front', '⤒', 'In front of every other frame on the page'),
        layer('forward', 'Forward', '↑', 'In front of the next frame'),
        layer('backward', 'Backward', '↓', 'Behind the frame below it'),
        layer('back', 'To back', '⤓', 'Behind every other frame on the page'),
      ],
    },
    {
      name: 'Frame',
      pri: 3,
      items: [
        { id: 'frame-fit', label: 'Fit height', icon: '⇕', tip: 'Make the frame as tall as what it shows', run: frames.fit },
        { id: 'frame-lock', label: 'Lock', icon: '🔒', tip: 'Keep the frame from being moved, resized or deleted', run: () => frames.lock() },
        { id: 'frame-delete', label: 'Delete', icon: '✕', tip: 'Take the frame out with what it holds (Delete)', run: frames.remove },
      ],
    },
    {
      name: 'Page',
      pri: 2,
      items: [
        { label: 'Add page', icon: '＋', tip: 'Another free-layout page after this one', run: () => frames.newPage('next') },
        { label: 'Delete page', icon: '⊖', tip: 'Take this free-layout page out with all that is on it', run: frames.deletePage },
        { id: 'frame-lists', label: 'Frame lists', icon: '≣', also: 'layers reading order', tip: 'Show or hide the lists of layers and of the reading order', run: () => showLists() },
      ],
    },
  ],
};

/** The Insert tab's Free-layout page button: where the page goes. */
export function freePageMenu(e) {
  const r = e.currentTarget.getBoundingClientRect();
  popMenu(
    [
      ...(frames.now() ? [['After this free-layout page', () => frames.newPage('next')]] : []),
      ['Before this section', () => frames.newPage('before'), 'A cover, or a page between two chapters'],
      ['After this section', () => frames.newPage('after'), 'A back cover, or a page between two chapters'],
    ],
    r.left,
    r.bottom + 4,
    'Free-layout page',
  );
}

// ---------------------------------------------------------------- following the frame

const FIELDS = ['x', 'y', 'w', 'h', 'inset'];

function showFields() {
  const now = frames.now();
  const frame = now?.frame;
  const unit = windowUnit();
  for (const name of FIELDS) {
    const box = $(`frame-${name}`);
    const value = frame && (name === 'inset' ? frame.inset || 0 : frame.rect[name]);
    if (document.activeElement !== box) box.value = frame ? fromMm(value / 10, unit) : '';
    box.disabled = !frame || (name === 'inset' ? frame.content.type === 'shape' : Boolean(frame.locked));
  }
  for (const el of document.querySelectorAll('.frame-unit')) el.textContent = unitName(unit);
  const width = $('frame-line-width');
  if (document.activeElement !== width) width.value = frame?.line ? String(frame.line.width / 10) : '';
  width.disabled = !frame;
  $('frame-fill').disabled = !frame || now.kind === 'line';
  $('frame-line').disabled = !frame;
  $('frame-fill').style.borderBottomColor = frame?.fill || 'transparent';
  $('frame-line').style.borderBottomColor = frame?.line?.color || 'transparent';
  for (const where of ['front', 'forward', 'backward', 'back']) {
    const i = frame ? now.frames.indexOf(frame) : -1;
    const up = where === 'front' || where === 'forward';
    $(`frame-layer-${where}`).disabled = !frame || i === (up ? now.frames.length - 1 : 0);
  }
  // Of linked frames, only the last one's text can end below its foot.
  $('frame-fit').disabled = !now?.ends || Boolean(frame.locked);
  $('frame-link').disabled = now?.kind !== 'text';
  $('frame-unlink').disabled = !now?.linked;
  $('frame-lock').disabled = !frame;
  $('frame-lock').classList.toggle('btn-active', Boolean(frame?.locked));
  $('frame-lock').setAttribute('aria-pressed', String(Boolean(frame?.locked)));
  $('frame-delete').disabled = !frame;
}

/** A number typed in the box for `name` goes to the frame. */
function takeField(name) {
  const unit = windowUnit();
  const mm = toMm(Number($(`frame-${name}`).value), unit);
  const [low, high] = LIMITS[name];
  const now = frames.now();
  // A level or upright line has no height or width.
  const flat = mm === 0 && now?.kind === 'line' && ((name === 'h' && now.frame.rect.w) || (name === 'w' && now.frame.rect.h));
  if ($(`frame-${name}`).value === '' || !(flat || (mm >= low && mm <= high))) {
    toast(`Type a length of ${limitsText(low, high, unit)}.`);
    showFields();
    return;
  }
  const tenths = Math.round(mm * 10);
  if (name === 'inset') frames.change((f) => ({ ...f, inset: tenths }), 'Frame inset');
  else frames.change((f) => ({ ...f, rect: { ...f.rect, [name]: tenths } }), name === 'x' || name === 'y' ? 'Move frame' : 'Resize frame');
}

function takeLineWidth() {
  const tenths = Math.round(Number($('frame-line-width').value) * 10);
  if (!(tenths >= 0 && tenths <= THICKEST)) {
    toast(`A frame’s line is up to ${THICKEST / 10} mm thick.`);
    showFields();
    return;
  }
  frames.change((f) => ({ ...f, line: tenths ? { color: f.line?.color || '#1F4E79', width: tenths } : null }), 'Frame line');
}

export function initFrameTab() {
  const entry = (box, take) => {
    box.addEventListener('change', take);
    box.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') {
        box.blur();
        showFields();
      }
      if (e.key === 'Enter' || e.key === 'Escape') focusDocument();
    });
  };
  for (const name of FIELDS) entry($(`frame-${name}`), () => takeField(name));
  entry($('frame-line-width'), takeLineWidth);
  for (const [id, run] of [['frame-fill', setFill], ['frame-line', setLine]]) {
    $(id).addEventListener('mousedown', (e) => e.preventDefault());
    $(id).addEventListener('click', run);
  }
  on('frame-tool', (kind) => {
    for (const [name, b] of [...Object.keys(KINDS).map((k) => [k, $(`frame-draw-${k}`)]), ['link', $('frame-link')]]) {
      if (!b) continue;
      b.classList.toggle('btn-active', name === kind);
      b.setAttribute('aria-pressed', String(name === kind));
    }
  });
  on('frame-changed', showFields);
  on('units-changed', showFields);
  showFields();
  emit('frame-tool', null);
}
