// The Documents panel's rules (Phase MD), without the page: where a document
// or group goes when it is moved, and what the panel says.
// `groups` is the list the app core answers `documents` with.

/** Where the document `id` is: its group's place and its place in it. */
export function placeOf(groups, id) {
  for (const [group, g] of groups.entries()) {
    const at = g.documents.findIndex((d) => d.id === id);
    if (at >= 0) return { group, at };
  }
  return null;
}

/** Where one step up (-1) or down (1) takes a document: inside its group,
 * then on into the group before or after. Null when it is at the end. */
export function stepPlace(groups, id, step) {
  const from = placeOf(groups, id);
  if (!from) return null;
  const at = from.at + step;
  if (at >= 0 && at < groups[from.group].documents.length) return { group: groups[from.group].name, at };
  const next = groups[from.group + step];
  if (!next) return null;
  return { group: next.name, at: step < 0 ? next.documents.length : 0 };
}

/** Where a document dropped on another goes: that one's place, or after it
 * with `below`. The place is counted without the document moved, as the app
 * core counts it. Null when it stays where it is. */
export function dropPlace(groups, id, onto, below) {
  const from = placeOf(groups, id);
  const to = placeOf(groups, onto);
  if (!from || !to || id === onto) return null;
  let at = to.at + (below ? 1 : 0);
  if (from.group === to.group && from.at < at) at -= 1;
  if (from.group === to.group && from.at === at) return null;
  return { group: groups[to.group].name, at };
}

/** A name for a new group that no group has. */
export function freeGroupName(groups) {
  const taken = new Set(groups.map((g) => g.name.toLowerCase()));
  let n = 1;
  let name = 'New group';
  while (taken.has(name.toLowerCase())) {
    n += 1;
    name = `New group ${n}`;
  }
  return name;
}

/** The note after a delete. Nothing is asked first, because it can be taken
 * back. */
export const deletedNote = (what) => `${what} was deleted. You can bring it back until you close this report.`;

/** The report's name in the top bar: with the open document's when the file
 * has more than one. */
export function fileTitle(state) {
  const file = state.file_name || 'Not saved yet';
  return state.documents > 1 ? `${file} › ${state.document_name}` : file;
}
