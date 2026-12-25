// The forms of the Page setup and Page design windows (Phase WP): labelled
// fields built from a list of values, and the values read back.
import { h } from './dom.js';
import { isLength, lengthInput, readLength } from './units.js';

/** Builds fields for `values`, with ids that start with `prefix`. Each
 * builder gives the row to show (`length`: a length in mm, shown in the
 * user's unit); `inputs` has the inputs by field, and
 * `read` gives all their values. */
export function formFields(prefix, values) {
  const inputs = {};
  const field = (id, label, input) => {
    input.id = `${prefix}-${id}`;
    inputs[id] = input;
    return h('label', { class: 'field' }, h('span', { class: 'panel-label' }, label), input);
  };
  const pick = (id, label, options) => {
    const select = h('select', null, options.map(([value, text]) => h('option', { value }, text)));
    const row = field(id, label, select);
    select.value = values[id];
    return row;
  };
  const text = (id, label) => field(id, label, h('input', { type: 'text', value: values[id], maxlength: '200' }));
  const number = (id, label) => field(id, label, h('input', { type: 'number', step: 'any', value: values[id] }));
  const length = (id, label) => field(id, label, lengthInput(values[id]));
  const color = (id, label) => field(id, label, h('input', { type: 'color', value: values[id].toLowerCase() }));
  const tick = (id, label) => {
    inputs[id] = h('input', { id: `${prefix}-${id}`, type: 'checkbox', checked: values[id] });
    return h('label', { class: 'check-row' }, inputs[id], ' ', label);
  };
  const read = () =>
    Object.fromEntries(
      Object.entries(inputs).map(([id, input]) => {
        if (input.type === 'checkbox') return [id, input.checked];
        if (isLength(input)) return [id, readLength(input)];
        // An empty box is not 0.
        if (input.type === 'number') return [id, input.value.trim() === '' ? NaN : Number(input.value)];
        return [id, input.value];
      }),
    );
  return { inputs, pick, text, number, length, color, tick, read };
}

export const row = (...fields) => h('div', { class: 'ps-row' }, fields);
export const ticks = (...fields) => h('div', { class: 'ps-ticks' }, fields);
export const heading = (words) => h('div', { class: 'ps-heading' }, words);
