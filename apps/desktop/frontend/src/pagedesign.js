// Layout > Page design (Phase WP): the watermark, page background and page
// border of the Master Page that the section with the caret is on. Each can
// be put on every master page of the report instead.
import { assetUrl } from './assets.js';
import { dialog } from './calc.js';
import { h, show, toast } from './dom.js';
import { call } from './ipc.js';
import { designFromForm, edgeNames, formFromDesign, LINES, sameEverywhere, WATERMARKS } from './pagedesignmodel.js';
import { formFields, heading, row, ticks } from './pageform.js';
import { sendSetup, setupTarget } from './pagesetup.js';

const PARTS = ['watermark', 'background', 'border'];

/** A box to choose a picture of the report in: `input` holds its name. */
function pictureField(label, input) {
  const shown = h('img', { class: 'pd-picture', alt: '' });
  const choose = h('button', { type: 'button', class: 'btn-subtle btn-xs' });
  const remove = h('button', { type: 'button', class: 'btn-subtle btn-xs' }, 'Remove');
  const draw = async () => {
    choose.textContent = input.value ? 'Change…' : 'Choose…';
    show(remove, Boolean(input.value));
    show(shown, Boolean(input.value));
    const asset = input.value;
    const url = asset && (await assetUrl(asset));
    if (url && input.value === asset) shown.src = url;
  };
  const put = (asset) => {
    input.value = asset;
    draw();
    input.dispatchEvent(new Event('input', { bubbles: true }));
  };
  choose.addEventListener('click', async () => {
    const r = await call('insert_image');
    if (r.kind === 'error') toast(r.message, 'error');
    else if (r.kind === 'image') put(r.asset);
  });
  remove.addEventListener('click', () => put(''));
  draw();
  return h('div', { class: 'field' }, h('span', { class: 'panel-label' }, label), h('div', { class: 'pd-pick' }, input, shown, choose, remove));
}

function designForm(values, mirrored) {
  const f = formFields('pd', values);
  const picture = (id, label) => {
    f.inputs[id] = h('input', { type: 'hidden', id: `pd-${id}`, value: values[id] });
    return pictureField(label, f.inputs[id]);
  };
  const everywhere = (part) => f.tick(`all-${part}`, 'On every master page of the report');
  const edges = edgeNames(mirrored);

  const words = row(f.text('text', 'Words'), f.number('size', 'Size (points)'), f.color('markcolor', 'Colour'));
  const logo = row(picture('markpicture', 'Picture'), f.number('markwidth', 'Width (% of the page)'));
  const mark = row(f.number('strength', 'Strength (%)'), f.tick('straight', 'Straight, not slanted'));
  const bandLook = [f.number('bandwidth', 'Width (mm)'), f.color('bandcolor', 'Colour')];
  const pictureStrength = f.number('picturestrength', 'Strength (%)');
  const line = [f.number('thickness', 'Thickness (points)'), f.number('distance', 'From the paper’s edge (mm)'), f.color('linecolor', 'Colour')];
  const sides = ticks(edges.map(([id, label]) => f.tick(id, label)));
  const wrong = h('p', { class: 'muted', id: 'pd-wrong', role: 'status' });
  const node = h(
    'div',
    { class: 'page-setup' },
    h('div', { class: 'ps-heading' }, 'Watermark'),
    row(f.pick('mark', 'Show', WATERMARKS)),
    words,
    logo,
    mark,
    ticks(everywhere('watermark')),
    heading('Background'),
    row(f.tick('colored', 'Colour the page'), f.color('color', 'Page colour')),
    row(picture('picture', 'Picture over the whole page'), pictureStrength),
    row(f.pick('band', 'Coloured band', [['none', 'None'], ...edges]), bandLook),
    ticks(everywhere('background')),
    heading('Border'),
    row(f.pick('line', 'Line', LINES), line),
    sides,
    ticks(everywhere('border')),
    wrong,
  );
  const follow = () => {
    const { mark: kind, band, line: style, colored, picture: photo } = f.read();
    show(words, kind === 'words');
    show(logo, kind === 'picture');
    show(mark, kind !== 'none');
    f.inputs.color.disabled = !colored;
    show(pictureStrength, Boolean(photo));
    for (const field of bandLook) show(field, band !== 'none');
    for (const field of [...line, sides]) show(field, style !== 'none');
    wrong.textContent = designFromForm(f.read()).error || '';
  };
  node.addEventListener('input', follow);
  follow();
  return { node, read: f.read };
}

/** Opens the Page design window for the section the caret is in. */
export function openPageDesign() {
  const target = setupTarget();
  if (!target) return;
  const { section, look, looks, used } = target;
  const same = sameEverywhere(Object.values(looks).map((l) => l.setup));
  const values = formFromDesign(look.setup);
  for (const part of PARTS) values[`all-${part}`] = same[part];
  const form = designForm(values, look.setup.mirror_margins);
  const intro = h('p', { class: 'muted' }, `Drawn behind the text of ${used} on ${look.label}.`);
  dialog('Page design', h('div', null, intro, form.node), [], 'Apply', () => {
    const read = form.read();
    const { design, error } = designFromForm(read);
    if (error) {
      toast(error, 'error');
      return false;
    }
    const chosen = (everywhere) => Object.fromEntries(PARTS.filter((p) => read[`all-${p}`] === everywhere).map((p) => [p, design[p]]));
    return sendSetup({ master_page: section.master_page, setup: chosen(false), all_pages: chosen(true) });
  });
}
