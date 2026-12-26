// Lengths in the units the user picks. The report and the app core keep
// millimetres; only what is shown and typed changes. Pure functions, so
// they can be tested without a page.

/** The choices in View, as `[value, words]`. */
export const UNITS = [
  ['auto', 'Automatic units'],
  ['mm', 'Millimetres'],
  ['cm', 'Centimetres'],
  ['inch', 'Inches'],
];

const MM_IN = { mm: 1, cm: 10, inch: 25.4 };
/** What a dragged margin moves by, in mm: half a mm, or 1/16 inch. */
const STEP_MM = { mm: 0.5, cm: 0.5, inch: 25.4 / 16 };
/** A ruler's marks: how many to a numbered one, and what that one is. */
const SCALES = { mm: { parts: 2, big: 10, label: 10 }, cm: { parts: 2, big: 10, label: 1 }, inch: { parts: 8, big: 25.4, label: 1 } };

/** How `unit` is written. */
export const unitName = (unit) => (unit === 'inch' ? 'in' : unit);

const rounded = (value, digits) => Number(value.toFixed(digits));

/** `mm` as the number to show in `unit`. */
export const fromMm = (mm, unit) => rounded(mm / MM_IN[unit], 3);

/** A number typed in `unit`, in mm to the nearest hundredth. */
export const toMm = (value, unit) => rounded(value * MM_IN[unit], 2);

/** What was typed in a length's box, in mm: NaN when it is empty. A box
 * that still shows `mm` as it was gives exactly that, not the rounded
 * number on show. */
export function typedMm(typed, mm, unit) {
  const text = String(typed).trim();
  if (text === '') return NaN;
  return Number.isFinite(mm) && Number(text) === fromMm(mm, unit) ? mm : toMm(Number(text), unit);
}

/** A length in words: "12.5 mm", "0.49 in". */
export const lengthText = (mm, unit) => `${rounded(mm / MM_IN[unit], unit === 'mm' ? 1 : 2)} ${unitName(unit)}`;

/** The limits of a length in words: "5 to 80 mm". */
export const limitsText = (low, high, unit) => `${rounded(low / MM_IN[unit], 2)} to ${lengthText(high, unit)}`;

/** `mm` to the nearest step of a drag. */
export const snapped = (mm, unit) => rounded(Math.round(mm / STEP_MM[unit]) * STEP_MM[unit], 2);

/** The marks of a ruler `length` mm long: `{ mm, big, label }`. */
export function rulerMarks(length, unit) {
  const { parts, big, label } = SCALES[unit];
  const marks = [];
  for (let i = 0; (i * big) / parts <= length; i += 1) {
    const whole = i % parts === 0;
    marks.push({ mm: (i * big) / parts, big: whole, label: whole && i ? String((i / parts) * label) : '' });
  }
  return marks;
}
