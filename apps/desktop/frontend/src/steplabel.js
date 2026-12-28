// What Undo calls a change to the look of words. Such a change is a step of
// its own: without a label it would join the typing before it, and one undo
// would take both back.
import { AddMarkStep, RemoveMarkStep } from 'prosemirror-transform';

const LABELS = {
  bold: 'Bold',
  italic: 'Italic',
  underline: 'Underline',
  strike: 'Strikethrough',
  color: 'Text colour',
  highlight: 'Highlight',
  font: 'Font',
  size: 'Font size',
  small_caps: 'Small caps',
  letter_spacing: 'Letter spacing',
  own_style: 'Style',
  link: 'Link',
};

/** The label for a transaction that changes marks alone, else null. */
export function markLabel(tr) {
  const names = new Set();
  for (const step of tr.steps) {
    if (!(step instanceof AddMarkStep || step instanceof RemoveMarkStep)) return null;
    // `formatted` only notes that a tracked change was made.
    if (step.mark.type.name !== 'formatted') names.add(step.mark.type.name);
  }
  if (!names.size) return null;
  return (names.size === 1 && LABELS[[...names][0]]) || 'Formatting';
}
