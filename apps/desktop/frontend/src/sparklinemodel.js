// A sparkline as the editor keeps it (every attribute set) and as the file
// has it (defaults left out, as the app core writes it). No page needed.

/** The app core's colour for a sparkline that names none
 * (`docugrid-typeset/src/sparkline.rs`). */
export const DEFAULT_COLOR = '#1D4ED8';

/** The app core's sparkline (`reference`, `style`, `color`). */
export function toAst({ reference, style, color }) {
  return { reference, ...(style === 'bars' ? { style } : {}), ...(color ? { color } : {}) };
}

/** The editor's attributes, from the file or from the window's fields. */
export function toAttrs({ reference, style, color }) {
  const named = color && color.toUpperCase() !== DEFAULT_COLOR ? color : null;
  return { reference: String(reference || '').trim(), style: style === 'bars' ? 'bars' : 'line', color: named };
}
