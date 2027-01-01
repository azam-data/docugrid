// Layout > Fonts in the file (Phase 17): how the report's file holds the PC's
// fonts that it uses, and whether it keeps them whole for others to write
// with. The core says what comes of it; nothing is worked out here.
import { dialog } from './calc.js';
import { h, toast } from './dom.js';
import { call } from './ipc.js';
import { focusDocument } from './pageedit.js';
import { formFields, heading } from './pageform.js';
import { changeTheme } from './themechange.js';

/** The fonts, each with what the core says of it. */
function fontList(fonts) {
  if (!fonts.length) return h('p', { class: 'muted' }, 'This report uses only the fonts that come with DocuGrid. Every PC with DocuGrid has them, so none is kept in the file.');
  return h('ul', { class: 'fonts-in-file' }, fonts.map((f) => h('li', null, h('strong', null, f.family), `: ${f.note}`)));
}

/** Opens the Fonts in the file window. */
export async function openFontsInFile() {
  const answer = await call('fonts');
  if (answer.kind !== 'fonts') {
    toast(answer.message || 'The fonts could not be listed.', 'error');
    return;
  }
  const { tick, read } = formFields('ff', { whole: answer.keep_whole });
  const form = h(
    'div',
    { class: 'page-setup' },
    fontList(answer.in_file),
    heading('For others who go on writing'),
    tick('whole', 'Keep whole fonts in this report'),
    h('p', { class: 'muted' }, 'Someone without your fonts can then type any letter in them, and use bold and italic. The file is much larger. It is done when you save.'),
  );
  dialog('Fonts in the file', form, [], 'Apply', async () => {
    const on = read().whole;
    if (on !== answer.keep_whole) {
      if (!(await changeTheme('set_whole_fonts', { on }, 'This could not be changed.'))) return false;
      toast(on ? 'Whole fonts are kept from the next save on, as far as this PC has them.' : 'Only the letters used are kept from the next save on, where this PC has the font.');
    }
    window.setTimeout(focusDocument, 0);
    return true;
  });
}
