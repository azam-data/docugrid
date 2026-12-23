// The list of Calc tables and their columns to pick a reference from: for a
// live value and for a sparkline.
import { h } from './dom.js';

/** A button for each column of `tables` (the app core's `calc_overview`);
 * `pick` gets the reference, such as `Capital[Total]`. */
export function columnList(tables, pick) {
  if (!tables.length) return h('div', { class: 'muted' }, 'No tables yet. Make one in Tables & Calc or send data from the Data Panel.');
  const button = (reference, column) => h('button', { class: 'picker-item', type: 'button', onclick: () => pick(reference) }, column);
  return tables.map((t) => h('div', { class: 'picker-group' }, h('div', { class: 'picker-title' }, t.name), t.columns.map((c) => button(`${t.name}[${c}]`, c))));
}
