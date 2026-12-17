// The font lists for the Font box and the Document font box (page view
// part 3): fonts bundled with DocuGrid, then fonts installed on this PC.
// Only names and licence flags come from the core, never file paths.

/** Why a PC font is marked, from its licence (embedding permission). */
const NOTES = {
  never: 'its licence does not allow PDFs',
  pdf_only: 'kept out of the .dgd file by its licence',
};

/**
 * Option groups for a font box, from the `fonts` answer.
 * `current` is a font the document already names; when it is in neither
 * list (a file from another PC) it is added as "not on this PC".
 * Returns [{ label, options: [{ value, label, disabled, title }] }].
 */
export function fontGroups(answer, current) {
  const bundled = (answer && answer.families) || [];
  const installed = (answer && answer.installed) || [];
  const groups = [
    {
      label: 'Bundled with DocuGrid',
      options: bundled.map((f) => ({ value: f, label: f, disabled: false, title: 'Bundled: works on every PC' })),
    },
  ];
  if (installed.length) {
    groups.push({
      label: 'On this PC',
      options: installed.map((f) => {
        const note = NOTES[f.embedding];
        const bangla = f.bangla ? '' : 'Bangla text uses Noto Sans Bengali';
        return {
          value: f.family,
          label: f.embedding === 'never' ? `${f.family} (not allowed in PDF)` : f.family,
          disabled: f.embedding === 'never',
          title: [note, bangla].filter(Boolean).join('; ') || 'Installed on this PC',
        };
      }),
    });
  }
  const known = new Set([...bundled, ...installed.map((f) => f.family)]);
  if (current && !known.has(current)) {
    groups.push({
      label: 'In this document',
      options: [
        {
          value: current,
          label: `${current} (not on this PC)`,
          disabled: false,
          title: 'The PDF uses the copy kept in the file, or Noto Sans if there is none',
        },
      ],
    });
  }
  return groups;
}

/** The CSS font list for the editor: the document font, then Noto. */
export function cssFontList(font) {
  const noto = '"Noto Sans", "Noto Sans Bengali", "Noto Naskh Arabic", sans-serif';
  return font ? `"${font}", ${noto}` : noto;
}
