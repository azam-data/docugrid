// The column picker shown when a file is added to the Data panel (part
// 4b-7c): the pure parts, unit-tested.

/** The step type a column already has, from the type DuckDB read. */
export function detectedType(type) {
  const t = String(type || '').toUpperCase();
  if (t === 'BOOLEAN') return 'true_false';
  if (/^U?(TINYINT|SMALLINT|INTEGER|BIGINT|HUGEINT)$/.test(t)) return 'whole';
  if (/^(DOUBLE|FLOAT|REAL|DECIMAL)/.test(t)) return 'number';
  if (t === 'DATE') return 'date';
  if (t === 'VARCHAR' || t === 'TEXT') return 'text';
  return null;
}

/** Up to `n` different values of column `i`, picked at random. */
export function sampleValues(rows, i, n = 3, random = Math.random) {
  const seen = new Set();
  for (const row of rows) {
    const v = row[i];
    if (v !== null && v !== undefined && v !== '') seen.add(v);
  }
  const all = [...seen];
  for (let k = all.length - 1; k > 0; k--) {
    const j = Math.floor(random() * (k + 1));
    [all[k], all[j]] = [all[j], all[k]];
  }
  return all.slice(0, n);
}

/**
 * The Applied Steps that make a file's columns what the picker shows: remove
 * the left-out ones, change types, then rename. Every step names columns by
 * the names the file has, except the renames' new names.
 */
export function pickedSteps(cols) {
  const steps = [];
  const dropped = cols.filter((c) => !c.keep).map((c) => c.name);
  if (dropped.length) steps.push({ op: 'drop', columns: dropped });
  const kept = cols.filter((c) => c.keep);
  const byType = new Map();
  for (const c of kept) {
    if (c.type && c.type !== c.detected) byType.set(c.type, [...(byType.get(c.type) || []), c.name]);
  }
  for (const [to, columns] of byType) steps.push({ op: 'change_type', columns, to });
  const renames = kept.filter((c) => c.rename && c.rename !== c.name).map((c) => ({ from: c.name, to: c.rename }));
  if (renames.length) steps.push({ op: 'rename', renames });
  return steps;
}
