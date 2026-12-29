// The picture tools of the Picture tab (Phase 14): cropping with handles on
// the pages or by numbers, turning, and a border. The sums are
// `picturemodel.js`'s.
import { $, h, toast } from './dom.js';
import { on } from './store.js';
import { editorCommands, editorView } from './editor.js';
import { editorMode, focusDocument, pagesBlock, pagesCanvas } from './pageedit.js';
import { changeFrame, frameOfBlock, kindOf } from './canvasdoc.js';
import { MIN_SIDE } from './canvasmodel.js';
import { pickColor } from './frametab.js';
import { assetUrl } from './assets.js';
import { cropSide, dragCrop, frameAfter, kept, NO_CROP, pictureAfter, SIDES, storedCrop, turnedBy, wholeTurn } from './picturemodel.js';

const TENTHS = 254 / 72;
const THICKEST = 50;
const USUAL_COLOR = '#1F4E79';
const HANDLES = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'];

const onPages = () => editorMode() === 'pages';

/** The picture selected, its block's id, or null. */
function selectedPicture() {
  const now = onPages() ? pagesBlock.selected() : editorCommands.selectedBlock();
  return now?.kind === 'image' ? now.block : null;
}

// ---------------------------------------------------------------- changes

/** The transaction that gives picture `block` the look `change` asks for;
 * `box`: where it is on the pages (`FigureBox`), when it is there. `change` is
 * what is new in the look, or a function of the look that gives it. */
function build(block, change, label, box) {
  const { state } = editorView();
  let at = null;
  state.doc.descendants((node, pos) => {
    if (node.attrs.id === block) at = { node, pos };
    return !at && node.type.name === 'section';
  });
  if (!at) return null;
  const { crop, rotate, border, width } = at.node.attrs;
  const now = { crop, rotate, border, width };
  const found = frameOfBlock(state.doc, block);
  const alone = found && kindOf(found.section, found.frame) === 'image';
  const next = pictureAfter(now, typeof change === 'function' ? change(now) : change, box && pagesBlock.shown(box));
  if (JSON.stringify(next) === JSON.stringify(now)) return null;
  // In a frame of its own the picture fills the frame, which goes along.
  if (alone) next.width = box ? 100 : width;
  let tr = null;
  if (alone && box) {
    if (found.frame.locked) {
      toast('This frame is locked. Unlock it on the Frame tab first.');
      return null;
    }
    const [w, height] = box.own || [box.right - box.left, box.bottom - box.top];
    const own = { w: w * TENTHS, h: height * TENTHS };
    const fitted = frameAfter(found.frame, now, next, own);
    if (fitted.rect.w < MIN_SIDE || fitted.rect.h < MIN_SIDE) {
      toast('The picture would be too small. Make its frame larger first.');
      return null;
    }
    tr = changeFrame(state, found.section, found.frame.id, () => fitted, label);
  }
  return (tr || state.tr).setNodeMarkup(at.pos, null, { ...at.node.attrs, ...next }).setMeta('label', label);
}

/** Changes picture `block`, as one undo step. */
function changePicture(block, change, label, box = null) {
  const make = (where) => {
    const tr = build(block, change, label, where);
    if (!tr) return false;
    editorView().dispatch(tr);
    return true;
  };
  if (onPages()) pagesBlock.change(async () => make(box || (await pagesBlock.boxOf(block))));
  else make(null);
}

const lookOf = (block) => editorCommands.picture(block);

/** A command on the selected picture: `run(block, look, event)`. */
const withPicture = (run) => (e) => {
  const block = selectedPicture();
  const look = block && lookOf(block);
  if (look) run(block, look, e);
};

const turnBy = (degrees) => withPicture((block) => {
  finishCrop(true);
  changePicture(block, (now) => ({ rotate: wholeTurn(now.rotate + degrees) }), 'Turn picture');
});

function setBorder(block, look, border) {
  changePicture(block, { border: border && { color: border.color || look.border?.color || USUAL_COLOR, width: border.width || look.border?.width || 5 } }, 'Picture border');
}

// ---------------------------------------------------------------- cropping on the pages

/** The crop being made on the pages: `{ block, look, box, url, next, el,
 * drag }`, or null. `next` is the crop so far. */
let cropping = null;

async function startCrop(block, look) {
  if (!onPages()) {
    toast('The crop handles are on the pages (View › Pages). Here, type how much to cut from each side.');
    return;
  }
  const [box, url] = await Promise.all([pagesBlock.boxOf(block), assetUrl(look.asset)]);
  if (!box || !url || cropping || selectedPicture() !== block) return;
  cropping = { block, look, box, url, next: look.crop || NO_CROP, el: null, drag: null };
  $('page-editor').classList.add('cropping');
  drawCrop();
  showCrop(cropping.next, true);
}

/** Ends cropping; with `keep`, the picture is cropped as shown. */
function finishCrop(keep) {
  if (!cropping) return;
  const { block, look, box, next, el } = cropping;
  cropping = null;
  el?.remove();
  $('page-editor').classList.remove('cropping');
  showCrop(look.crop, false);
  if (keep) changePicture(block, { crop: next }, 'Crop picture', box);
}

/** The whole picture's size on the screen, in CSS pixels before it is turned. */
function wholeSize({ box, look }) {
  const [w, height] = box.own || [box.right - box.left, box.bottom - box.top];
  const part = kept(look.crop);
  const px = pagesCanvas.scale();
  return { w: (w / part.w) * px, h: (height / part.h) * px };
}

/** Draws the whole picture over the cropped one, pale where it is cut away,
 * with the handles round what stays. All of it is placed from the middle of
 * the picture as it was (`el`), and turned with it. */
function drawCrop() {
  const { box, look, url, next } = cropping;
  const page = pagesCanvas.pages()[box.page];
  if (!page) return;
  const whole = wholeSize(cropping);
  const was = look.crop || NO_CROP;
  const part = kept(look.crop);
  const x = -(was.left / 1000 + part.w / 2) * whole.w;
  const y = -(was.top / 1000 + part.h / 2) * whole.h;
  const size = { width: `${whole.w}px`, height: `${whole.h}px` };
  const stays = kept(next);
  const [left, top] = [(next.left / 1000) * whole.w, (next.top / 1000) * whole.h];
  const stay = { left: `${x + left}px`, top: `${y + top}px`, width: `${stays.w * whole.w}px`, height: `${stays.h * whole.h}px` };
  const picture = (style) => h('img', { src: url, alt: '', draggable: 'false', style: { ...size, ...style } });
  const px = pagesCanvas.scale();
  const el = h(
    'div',
    { class: 'picture-crop', style: { left: `${((box.left + box.right) / 2) * px}px`, top: `${((box.top + box.bottom) / 2) * px}px`, transform: `rotate(${look.rotate}deg)` } },
    h('div', { class: 'crop-whole', style: { left: `${x}px`, top: `${y}px`, ...size } }, picture({})),
    h('div', { class: 'crop-stays', style: stay }, picture({ left: `${-left}px`, top: `${-top}px` })),
    h(
      'div',
      { class: 'crop-frame', 'data-crop': 'move', style: stay, title: 'Drag a handle to crop, or the picture to choose what stays. Enter crops, Esc leaves it as it was.' },
      HANDLES.map((handle) => h('div', { class: `frame-handle at-${handle}`, 'data-crop': handle, 'aria-hidden': 'true' })),
    ),
  );
  cropping.el?.remove();
  cropping.el = el;
  page.el.append(el);
}

function setCrop(crop) {
  cropping.next = crop;
  drawCrop();
  showCrop(crop, true);
}

/** A press while cropping: on the picture it drags; elsewhere, but for the
 * numbers and buttons of the tab, it crops the picture and goes on. */
function onPress(e) {
  if (!cropping) return;
  if (!cropping.el.contains(e.target)) {
    if (!e.target.closest?.('.picture-crop-tool')) finishCrop(true);
    return;
  }
  e.preventDefault();
  e.stopPropagation();
  const handle = e.target.closest('[data-crop]')?.dataset.crop;
  if (handle && e.button === 0) cropping.drag = { handle, x: e.clientX, y: e.clientY, from: cropping.next };
}

function onDrag(e) {
  const drag = cropping?.drag;
  if (!drag) return;
  e.stopPropagation();
  const way = turnedBy({ x: e.clientX - drag.x, y: e.clientY - drag.y }, -cropping.look.rotate);
  const whole = wholeSize(cropping);
  setCrop(dragCrop(drag.from, drag.handle, (way.x / whole.w) * 1000, (way.y / whole.h) * 1000));
}

/** Keys while cropping: Enter crops, Escape and Ctrl+Z leave the picture as
 * it was; no other key does anything to the report. */
function onKey(e) {
  if (!cropping || e.target.closest?.('.picture-crop-tool')) return;
  const undo = (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z';
  if (e.key === 'Enter') finishCrop(true);
  else if (e.key === 'Escape' || undo) finishCrop(false);
  else if (e.ctrlKey || e.metaKey || e.altKey || /^F\d/.test(e.key)) {
    if (!['Control', 'Meta', 'Alt'].includes(e.key)) finishCrop(true);
    return;
  }
  e.preventDefault();
  e.stopPropagation();
}

// ---------------------------------------------------------------- the tab

/** The groups of the Picture tab, for `blocktabs.js`; what they hold is in
 * index.html. */
export const pictureGroups = [
  {
    name: 'Crop',
    pri: 4,
    rows: [
      ['picture-crop', 'picture-crop-left-box', 'picture-crop-top-box'],
      ['picture-crop-none', 'picture-crop-right-box', 'picture-crop-bottom-box'],
    ],
  },
  { name: 'Rotate', pri: 4, rows: [['picture-turn-left', 'picture-turn-right'], ['picture-angle-box']] },
  { name: 'Border', pri: 4, rows: [['picture-border-width-box'], ['picture-border-color']] },
];

function put(id, value) {
  const box = $(id);
  if (document.activeElement !== box) box.value = value;
}

function showCrop(crop, busy) {
  for (const side of SIDES) put(`picture-crop-${side}`, (crop?.[side] || 0) / 10);
  $('picture-crop-none').disabled = !storedCrop(crop);
  $('picture-crop').classList.toggle('btn-active', busy);
  $('picture-crop').setAttribute('aria-pressed', String(busy));
}

/** Shows the look of picture `block` on the tab. */
export function showPicture(block) {
  const look = lookOf(block);
  if (!look) return;
  if (!cropping) showCrop(look.crop, false);
  put('picture-angle', look.rotate);
  put('picture-border-width', look.border ? look.border.width / 10 : '');
  $('picture-border-color').style.borderBottomColor = look.border?.color || 'transparent';
}

/** A number typed in a box goes to the picture: `take(value, block, look)`
 * answers what is wrong with it, or nothing. */
function entry(id, take) {
  const box = $(id);
  const back = () => {
    const block = selectedPicture();
    box.blur();
    if (block) showPicture(block);
  };
  box.addEventListener('change', withPicture((block, look) => {
    const wrong = take(Number(box.value), block, look);
    if (!wrong) return;
    toast(wrong);
    back();
  }));
  box.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      finishCrop(false);
      back();
    }
    if (e.key === 'Enter' || e.key === 'Escape') focusDocument();
  });
}

function takeSide(side, percent, block, look) {
  const crop = cropping ? cropping.next : look.crop;
  const next = cropSide(crop, side, percent * 10);
  if (!(percent >= 0) || next[side] !== Math.round(percent * 10)) return 'At least 5% of the picture’s width and height has to stay.';
  if (cropping) setCrop(next);
  else changePicture(block, { crop: next }, 'Crop picture');
  return null;
}

export function initPictureEdit() {
  const press = (id, run) => {
    $(id).addEventListener('mousedown', (e) => e.preventDefault());
    $(id).addEventListener('click', run);
  };
  press('picture-crop', withPicture((block, look) => {
    if (cropping) finishCrop(true);
    else startCrop(block, look);
  }));
  press('picture-crop-none', withPicture((block) => {
    if (cropping) setCrop(NO_CROP);
    else changePicture(block, { crop: null }, 'Crop picture');
  }));
  for (const side of SIDES) entry(`picture-crop-${side}`, (percent, block, look) => takeSide(side, percent, block, look));
  press('picture-turn-left', turnBy(-90));
  press('picture-turn-right', turnBy(90));
  entry('picture-angle', (degrees, block) => {
    if (!(Math.abs(degrees) <= 360)) return 'Type an angle from -360 to 360 degrees.';
    changePicture(block, { rotate: wholeTurn(degrees) }, 'Turn picture');
    return null;
  });
  entry('picture-border-width', (mm, block, look) => {
    const width = Math.round(mm * 10);
    if (!(width >= 0 && width <= THICKEST)) return `A picture’s border is up to ${THICKEST / 10} mm thick.`;
    setBorder(block, look, width ? { width } : null);
    return null;
  });
  press('picture-border-color', withPicture((block, look, e) => {
    pickColor(e.currentTarget, 'Border', look.border?.color, 'No border', (color) => setBorder(block, look, color ? { color } : null));
  }));
  window.addEventListener('mousedown', onPress, true);
  window.addEventListener('mousemove', onDrag, true);
  window.addEventListener('mouseup', () => {
    if (cropping) cropping.drag = null;
  }, true);
  window.addEventListener('keydown', onKey, true);
  on('pages-zoomed', () => cropping && drawCrop());
  for (const event of ['document-changed', 'document-loaded', 'editor-mode', 'final-text']) on(event, () => finishCrop(false));
}
