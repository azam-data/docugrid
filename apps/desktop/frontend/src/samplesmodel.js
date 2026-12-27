// The wording of the sample figures' bar (no DOM, so the unit tests can load it).

/** "Deposits", "Deposits and Loans", "Deposits, Loans and 3 more tables". */
function named(tables) {
  if (tables.length > 3) return `${tables.slice(0, 2).join(', ')} and ${tables.length - 2} more tables`;
  if (tables.length < 2) return tables.join('');
  return `${tables.slice(0, -1).join(', ')} and ${tables[tables.length - 1]}`;
}

/** `typed` are tables to type over, `pivots` pivot tables to refresh. */
export function samplesText(typed, pivots = []) {
  if (!typed.length) return `${named(pivots)} still ${pivots.length === 1 ? 'shows' : 'show'} the template's sample figures. Click Refresh All Data to work ${pivots.length === 1 ? 'it' : 'them'} out again.`;
  const then = pivots.length ? ', then click Refresh All Data' : '';
  return `The figures in ${named(typed)} are the template's samples. Type or paste your own over them${then}; the charts and values that read them follow.`;
}
