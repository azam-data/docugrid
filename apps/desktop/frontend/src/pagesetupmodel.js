// Page setup (Phase WP): between the window's form and a Master Page's setup
// as the app core has it (`PageSetup` in ipc.rs). Pure functions, so they can
// be tested without a page. The core checks every value again.

/** Paper sizes: the file's name, what the window calls it, and its upright
 * width and height in millimetres. */
export const PAPERS = [
  ['a4', 'A4 (210 × 297 mm)', 210, 297],
  ['a3', 'A3 (297 × 420 mm)', 297, 420],
  ['letter', 'Letter (8.5 × 11 in)', 215.9, 279.4],
  ['legal', 'Legal (8.5 × 14 in)', 215.9, 355.6],
];

export const ORIENTATIONS = [
  ['portrait', 'Portrait'],
  ['landscape', 'Landscape'],
];

export const SIDES = [
  ['left', 'Left'],
  ['right', 'Right'],
  ['top', 'Top'],
];

export const NUMBERINGS = [
  ['none', 'None'],
  ['arabic', '1, 2, 3'],
  ['lower_roman', 'i, ii, iii'],
  ['upper_roman', 'I, II, III'],
  ['bangla', '১, ২, ৩'],
  ['arabic_indic', '١, ٢, ٣'],
];

/** The lists a section can start with, in the order they are printed. */
export const LISTS = [
  ['table_of_contents', 'Contents'],
  ['list_of_tables', 'List of tables'],
  ['list_of_figures', 'List of figures'],
];

const MARGINS = ['top', 'bottom', 'left', 'right'];
const MIN_TEXT_MM = 30;

/** Where line numbers start again, as `[value, words]`; none for none. */
export const LINE_NUMBERS = [
  ['none', 'None'],
  ['page', 'Each page'],
  ['section', 'Each section'],
  ['report', 'Run on through the report'],
];

/** Upright width and height of a setup's paper, in millimetres. */
function paperSize(paper) {
  if (paper && paper.custom) return [paper.custom.width_mm, paper.custom.height_mm];
  const [, , width, height] = PAPERS.find(([id]) => id === paper) || PAPERS[0];
  return [width, height];
}

/** The form's values for `setup`. */
export function formFromSetup(setup) {
  const [width, height] = paperSize(setup.paper);
  const form = {
    name: setup.label,
    paper: setup.paper && setup.paper.custom ? 'custom' : setup.paper,
    width,
    height,
    orientation: setup.orientation,
    binding: setup.binding.width_mm,
    side: setup.binding.side,
    numbering: setup.numbering,
    restart: setup.restart_numbering,
    mirror: setup.mirror_margins,
    first: setup.different_first,
    even: setup.different_even,
    title: setup.show_document_title,
    lines: setup.line_numbers && setup.line_numbers.every > 0 ? setup.line_numbers.restart ?? 'page' : 'none',
    every: setup.line_numbers && setup.line_numbers.every > 0 ? setup.line_numbers.every : 1,
  };
  for (const m of MARGINS) form[m] = setup.margins[m];
  for (const [id] of LISTS) form[id] = setup.generated.includes(id);
  return form;
}

/** Width and height left for text, in millimetres. */
export function textArea(setup) {
  const [short, long] = paperSize(setup.paper);
  const [width, height] = setup.orientation === 'landscape' ? [long, short] : [short, long];
  const { margins: m, binding: b } = setup;
  const across = b.side === 'top' ? 0 : b.width_mm;
  return { width: width - m.left - m.right - across, height: height - m.top - m.bottom - (b.width_mm - across) };
}

const within = (v, low, high) => Number.isFinite(v) && v >= low && v <= high;

/** The form's values as `{ setup }`, or `{ error }` in words. */
export function setupFromForm(form) {
  const label = (form.name || '').trim();
  if (!label) return { error: 'Give the master page a name.' };
  let { paper, orientation } = form;
  if (paper === 'custom') {
    if (!within(form.width, 50, 558) || !within(form.height, 50, 558)) return { error: 'A custom paper size must be 50 to 558 mm each way.' };
    // The file keeps the size upright: wider than high is a landscape page.
    if (form.width > form.height) orientation = 'landscape';
    paper = { custom: { width_mm: Math.min(form.width, form.height), height_mm: Math.max(form.width, form.height) } };
  }
  if (!MARGINS.every((m) => within(form[m], 5, 80))) return { error: 'Margins must be 5 to 80 mm.' };
  if (!within(form.binding, 0, 50)) return { error: 'The binding margin must be 0 to 50 mm.' };
  const lines = form.lines ?? 'none';
  if (lines !== 'none' && !(Number.isInteger(form.every) && within(form.every, 1, 100))) return { error: 'Show every 1 to 100 line numbers.' };
  const setup = {
    label,
    paper,
    orientation,
    margins: Object.fromEntries(MARGINS.map((m) => [m, form[m]])),
    binding: { width_mm: form.binding, side: form.side },
    numbering: form.numbering,
    restart_numbering: form.restart,
    mirror_margins: form.mirror,
    different_first: form.first,
    different_even: form.even,
    show_document_title: form.title,
    generated: LISTS.map(([id]) => id).filter((id) => form[id]),
    // `every` 0 takes them away.
    line_numbers: lines === 'none' ? { every: 0 } : { restart: lines, every: form.every },
  };
  const area = textArea(setup);
  if (area.width < MIN_TEXT_MM || area.height < MIN_TEXT_MM) return { error: `The margins must leave at least ${MIN_TEXT_MM} mm for text each way.` };
  return { setup };
}

/** A free name for a copy of the page called `label`: "Report Body 2". */
export function copyName(label, taken) {
  const used = taken.map((t) => t.toLowerCase());
  const base = label.replace(/ \d+$/, '');
  let n = 2;
  while (used.includes(`${base} ${n}`.toLowerCase())) n += 1;
  return `${base} ${n}`;
}
