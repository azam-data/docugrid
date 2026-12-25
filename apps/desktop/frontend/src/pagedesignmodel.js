// Page design (Phase WP): between the window's form and what a Master Page
// draws behind the text, as the app core has it (`watermark`, `background`
// and `border` of `PageSetup` in ipc.rs). Pure functions, so they can be
// tested without a page. The core checks every value again.

export const WATERMARKS = [
  ['none', 'None'],
  ['words', 'Words'],
  ['picture', 'A picture'],
];

export const LINES = [
  ['none', 'None'],
  ['solid', 'Solid line'],
  ['dashed', 'Dashed line'],
  ['dotted', 'Dotted line'],
  ['double', 'Double line'],
];

export const EDGES = ['top', 'bottom', 'left', 'right'];

/** The edges with their names: with mirrored margins, left and right are the
 * bound edge and the outer one. */
export function edgeNames(mirrored) {
  return [
    ['top', 'Top'],
    ['bottom', 'Bottom'],
    ['left', mirrored ? 'Inside' : 'Left'],
    ['right', mirrored ? 'Outside' : 'Right'],
  ];
}

const PALE = '#F4F7FA';
const NAVY = '#0B3D6B';

/** The form's values for `setup`. Pictures are asset names, '' for none. */
export function formFromDesign({ watermark: w, background: b, border: r }) {
  const kind = w.picture ? 'picture' : w.text ? 'words' : 'none';
  const form = {
    mark: kind,
    text: w.text || 'DRAFT',
    size: w.size_pt || 64,
    markcolor: w.color,
    strength: w.opacity_percent,
    straight: Boolean(w.straight),
    markpicture: w.picture ? w.picture.asset : '',
    markwidth: w.picture ? w.picture.width_percent : 50,
    colored: Boolean(b.color),
    color: b.color || PALE,
    picture: b.picture ? b.picture.asset : '',
    picturestrength: b.picture ? b.picture.opacity_percent : 100,
    band: b.band ? b.band.edge : 'none',
    bandwidth: b.band ? b.band.width_mm : 15,
    bandcolor: b.band ? b.band.color : NAVY,
    line: r.edges.length ? r.style : 'none',
    thickness: r.width_pt,
    linecolor: r.color,
    distance: r.distance_mm,
  };
  for (const e of EDGES) form[e] = !r.edges.length || r.edges.includes(e);
  return form;
}

const within = (v, low, high) => Number.isFinite(v) && v >= low && v <= high;
const whole = (v, low, high) => Number.isInteger(v) && within(v, low, high);

function watermarkFrom(form) {
  const mark = { color: form.markcolor.toUpperCase(), opacity_percent: form.strength };
  if (form.straight) mark.straight = true;
  if (form.mark === 'none') return { mark: { text: '' } };
  if (!whole(form.strength, 0, 100)) return { error: 'The watermark’s strength must be 0 to 100 percent, without decimals.' };
  if (form.mark === 'words') {
    const text = form.text.trim();
    if (!text) return { error: 'Type the watermark’s words.' };
    if (!whole(form.size, 12, 300)) return { error: 'The watermark’s size must be 12 to 300 points, without decimals.' };
    return { mark: { ...mark, text, size_pt: form.size } };
  }
  if (!form.markpicture) return { error: 'Choose the watermark’s picture.' };
  if (!whole(form.markwidth, 5, 100)) return { error: 'The watermark’s width must be 5 to 100 percent of the page, without decimals.' };
  return { mark: { ...mark, picture: { asset: form.markpicture, width_percent: form.markwidth } } };
}

/** The form's values as `{ design }`, or `{ error }` in words. */
export function designFromForm(form) {
  const { mark: watermark, error } = watermarkFrom(form);
  if (error) return { error };
  const background = {};
  if (form.colored) background.color = form.color.toUpperCase();
  if (form.picture) {
    if (!whole(form.picturestrength, 0, 100)) return { error: 'The picture’s strength must be 0 to 100 percent, without decimals.' };
    background.picture = { asset: form.picture, opacity_percent: form.picturestrength };
  }
  if (form.band !== 'none') {
    if (!within(form.bandwidth, 1, 300)) return { error: 'The band must be 1 to 300 mm wide.' };
    background.band = { edge: form.band, width_mm: form.bandwidth, color: form.bandcolor.toUpperCase() };
  }
  let border = { edges: [] };
  if (form.line !== 'none') {
    const edges = EDGES.filter((e) => form[e]);
    if (!edges.length) return { error: 'Tick at least one side for the border, or choose None.' };
    if (!within(form.thickness, 0.25, 6)) return { error: 'The border must be 0.25 to 6 points thick.' };
    if (!within(form.distance, 3, 40)) return { error: 'The border must be 3 to 40 mm from the paper’s edge.' };
    border = { edges, style: form.line, width_pt: form.thickness, color: form.linecolor.toUpperCase(), distance_mm: form.distance };
  }
  return { design: { watermark, background, border } };
}

/** The parts that every one of `setups` has alike, by name: true only for a
 * part that draws something. */
export function sameEverywhere(setups) {
  const has = {
    watermark: (w) => Boolean(w.text || w.picture),
    background: (b) => Boolean(b.color || b.picture || b.band),
    border: (r) => r.edges.length > 0,
  };
  return Object.fromEntries(
    Object.entries(has).map(([part, drawn]) => {
      const all = setups.map((s) => JSON.stringify(s[part]));
      return [part, setups.length > 0 && drawn(setups[0][part]) && all.every((v) => v === all[0])];
    }),
  );
}
