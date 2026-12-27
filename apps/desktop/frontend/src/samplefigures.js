// The reminder that tables still hold a template's sample figures (Phase 12).

import { $, show, toast } from './dom.js';
import { samplesText } from './samplesmodel.js';
import { callInOrder } from './ipc.js';
import { absorb, emit, on, store } from './store.js';

const typed = () => (store.state && store.state.sample_tables) || [];
const pivots = () => (store.state && store.state.sample_pivots) || [];
const all = () => [...typed(), ...pivots()];

export function initSampleFigures() {
  on('state', () => {
    show($('samples-banner'), all().length > 0);
    $('samples-banner-text').textContent = samplesText(typed(), pivots());
  });
  $('btn-samples-show').addEventListener('click', () => emit('open-table', all()[0]));
  $('btn-samples-keep').addEventListener('click', async () => {
    const r = await callInOrder('keep_sample_figures', { tables: all() });
    if (r.kind === 'error') toast(r.message, 'error');
    else absorb(r);
  });
}
