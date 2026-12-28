// The Report look window (Phase 12) without the window: its ready-made
// looks, and its form from the report's `type_look` and back to what the app
// core takes (`ReportLook`).

/** Looks to start from. Whether headings are numbered is left as it is. */
export const READY_LOOKS = [
  { name: 'DocuGrid blue', body: 10.5, headings: [17, 13.5, 11.5], text: '#1F2328', heading: '#0B3D6B', link: '#0B5CAD', callout: '#EEF3F8' },
  { name: 'Black', body: 10.5, headings: [17, 13.5, 11.5], text: '#000000', heading: '#000000', link: '#1A3E72', callout: '#F2F2F2' },
  { name: 'Green', body: 10.5, headings: [17, 13.5, 11.5], text: '#1F2328', heading: '#14532D', link: '#166534', callout: '#EDF5EF' },
  { name: 'Burgundy', body: 10.5, headings: [17, 13.5, 11.5], text: '#1F2328', heading: '#6B1D2E', link: '#8C2F39', callout: '#F8EFF0' },
  { name: 'Compact', body: 9.5, headings: [14, 12, 10.5], text: '#1F2328', heading: '#0B3D6B', link: '#0B5CAD', callout: '#EEF3F8' },
  { name: 'Large print', body: 14, headings: [24, 19, 16], text: '#000000', heading: '#0B3D6B', link: '#0B5CAD', callout: '#EEF3F8' },
];

/** The sizes of Heading 1 to 6 where 4 to 6 follow Heading 3, as the app
 * core has them (`HeadingSizes::from_three`). */
export const sixSizes = (three) => [...three, ...[11, 10.5, 10].map((size) => Math.min(size, three[2]))];

/** The form's values for a ready-made look. */
export const formFromReady = ({ body, headings, text, heading, link, callout }) => ({
  body,
  ...Object.fromEntries(sixSizes(headings).map((size, i) => [`h${i + 1}`, size])),
  small: false,
  text,
  heading,
  link,
  callout,
});

/** The form's values for the report's `type_look`. `small`: Headings 4 to 6
 * have sizes of their own. */
export function formFromLook(look) {
  const headings = look.heading_size_pt.slice(0, 3);
  const form = formFromReady({ body: look.body_size_pt, headings, text: look.text_color, heading: look.heading_color, link: look.link_color, callout: look.callout_fill });
  look.heading_size_pt.forEach((size, i) => {
    form.small ||= size !== form[`h${i + 1}`];
    form[`h${i + 1}`] = size;
  });
  return { ...form, numbers: look.number_headings, font: look.font ?? '', hyphenate: look.hyphenate };
}

const within = (size, least, most) => size >= least && size <= most;

/** `{ look }` from the form's values (an empty number is NaN), or
 * `{ error }`. */
export function lookFromForm(values) {
  if (!within(values.body, 6, 24)) return { error: 'The text size must be 6 to 24 points.' };
  const sizes = [1, 2, 3, 4, 5, 6].slice(0, values.small ? 6 : 3).map((n) => values[`h${n}`]);
  if (!sizes.every((size) => within(size, 6, 48))) return { error: 'The sizes of headings must be 6 to 48 points.' };
  return {
    look: {
      body_size_pt: values.body,
      heading_size_pt: sizes,
      text_color: values.text.toUpperCase(),
      heading_color: values.heading.toUpperCase(),
      link_color: values.link.toUpperCase(),
      callout_fill: values.callout.toUpperCase(),
      number_headings: values.numbers,
      font: values.font,
      hyphenate: values.hyphenate,
    },
  };
}
