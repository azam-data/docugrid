// Layout > Report look (Phase 12): the sizes and colours of the whole
// report's text and headings in one window, with ready-made looks to start
// from and a sample. The theme keeps them (`set_report_look`).
import { dialog } from './calc.js';
import { h, show, toast } from './dom.js';
import { focusDocument } from './pageedit.js';
import { formFields, heading, row } from './pageform.js';
import { typeVars } from './pagelook.js';
import { formFromLook, formFromReady, lookFromForm, READY_LOOKS, sixSizes } from './reportlookmodel.js';
import { store } from './store.js';
import { changeTheme } from './themechange.js';

/** A few lines that `draw(look)` shows as the report would be. */
function lookSample(type) {
  const numbers = [h('span', null, '1  '), h('span', null, '1.1  ')];
  const node = h(
    'div',
    { class: 'look-sample', 'aria-hidden': 'true' },
    h('div', { class: 'look-h1' }, numbers[0], 'Heading 1'),
    h('div', { class: 'look-h2' }, numbers[1], 'Heading 2'),
    h('p', null, 'The report’s text, with ', h('span', { class: 'look-link' }, 'a link'), ' in it.'),
    h('p', { class: 'look-callout' }, 'A callout.'),
  );
  const draw = (look) => {
    const vars = typeVars({ ...type, ...look, heading_size_pt: look.heading_size_pt.length === 3 ? sixSizes(look.heading_size_pt) : look.heading_size_pt });
    for (const [name, value] of Object.entries(vars)) node.style.setProperty(name, value);
    for (const n of numbers) show(n, look.number_headings);
  };
  return { node, draw };
}

/** Opens the Report look window. */
export function openReportLook() {
  const type = store.state?.type_look;
  if (!type) return;
  const { inputs, number, color, tick, read } = formFields('rl', formFromLook(type));
  const sample = lookSample(type);
  const small = row(number('h4', 'Heading 4'), number('h5', 'Heading 5'), number('h6', 'Heading 6'));
  const follow = () => {
    show(small, inputs.small.checked);
    const { look } = lookFromForm(read());
    if (look) sample.draw(look);
  };
  const start = (ready) => {
    for (const [id, value] of Object.entries(formFromReady(ready))) {
      if (inputs[id].type === 'checkbox') inputs[id].checked = value;
      else inputs[id].value = inputs[id].type === 'color' ? value.toLowerCase() : value;
    }
    follow();
  };
  const form = h(
    'div',
    { class: 'page-setup report-look', oninput: follow },
    h('p', { class: 'muted' }, 'This is the look of the whole report. Text with a size, colour or style of its own keeps it.'),
    h('div', { class: 'look-ready', role: 'group', 'aria-label': 'Ready-made looks' }, READY_LOOKS.map((r) => h('button', { class: 'btn-subtle', type: 'button', onclick: () => start(r) }, r.name))),
    sample.node,
    heading('Sizes (points)'),
    row(number('body', 'Text'), number('h1', 'Heading 1'), number('h2', 'Heading 2'), number('h3', 'Heading 3')),
    tick('small', 'Set Headings 4 to 6 too'),
    small,
    heading('Colours'),
    row(color('text', 'Text'), color('heading', 'Headings'), color('link', 'Links'), color('callout', 'Callouts')),
    heading('Headings'),
    tick('numbers', 'Number the headings: 1, 1.1, 1.1.1'),
  );
  follow();
  dialog('Report look', form, [], 'Apply', async () => {
    const { look, error } = lookFromForm(read());
    if (error) {
      toast(error, 'error');
      return false;
    }
    if (!(await changeTheme('set_report_look', { look }, 'The look could not be changed.'))) return false;
    window.setTimeout(focusDocument, 0);
    return true;
  });
}
