// The units the user picked for lengths (View > Units), kept with their
// writing settings: for the rulers, and for the fields of the Page setup
// and Paragraph windows.
import { $, h, fill } from './dom.js';
import { emit, on } from './store.js';
import { fromMm, typedMm, UNITS } from './unitsmodel.js';
import { askWriting } from './writing.js';

let picked = 'auto';

export const rulerUnit = () => (picked === 'auto' ? 'cm' : picked);
export const windowUnit = () => (picked === 'auto' ? 'mm' : picked);

/** A box for a length of `mm`, shown in the windows' unit; `readLength`
 * gives it back in mm. */
export function lengthInput(mm, attrs) {
  const unit = windowUnit();
  const known = String(mm ?? '').trim() !== '';
  return h('input', { type: 'number', step: 'any', ...attrs, value: known ? fromMm(Number(mm), unit) : null, dataset: { mm: known ? mm : '', unit } });
}

export const isLength = (input) => input.dataset.unit !== undefined;

export function readLength(input) {
  const { mm, unit } = input.dataset;
  return typedMm(input.value, mm === '' ? NaN : Number(mm), unit);
}

export function initUnits() {
  const select = $('view-units');
  fill(select, UNITS.map(([value, words]) => h('option', { value }, words)));
  select.addEventListener('change', () => askWriting('set_writing_settings', { units: select.value }));
  on('writing-settings', ({ units }) => {
    select.value = units;
    if (units === picked) return;
    picked = units;
    emit('units-changed');
  });
}
