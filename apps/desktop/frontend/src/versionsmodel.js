// How versions and what changed between them read. No DOM.
import { whenLabel } from './recentmodel.js';

export const versionTitle = (v, now) => v.name || whenLabel(v.at, now);

export function versionDetail(v, now) {
  if (v.kind === 'named') return whenLabel(v.at, now);
  return v.kind === 'before' ? 'Kept before going back to an earlier version' : 'Kept when the report was saved';
}

const HOW = { added: 'added', removed: 'removed', changed: 'changed', moved: 'moved', look: 'looks different' };

/** A changed block's heading, and the heading of the report it is under. */
export function changeTitle(change) {
  const under = change.under && change.what !== 'Heading' ? `under “${change.under.split('\n')[0]}”` : '';
  return { title: `${change.what} ${HOW[change.kind]}`, under };
}

const count = (n, one) => `${n} ${one}${n === 1 ? '' : 's'}`;

/** One sentence for an answer of `compare_versions`. */
export function compareSummary(r) {
  const cells = r.cells.length + r.more_cells;
  const parts = [r.changes.length && `${count(r.changes.length, 'place')} in the report`, cells && `${count(cells, 'cell')} in Tables & Calc`, r.theme && 'the design (page setup, headers or fonts)'].filter(Boolean);
  if (!parts.length) return 'Nothing changed.';
  const last = parts.pop();
  return `Changed: ${parts.length ? `${parts.join(', ')} and ${last}` : last}.`;
}
