// Links between Data panel tables (part 4b-7d): the pure parts, unit-tested.
// A link says that a column of the "many" table matches a column of the
// "one" table, like a relationship in Power BI's model view.

/** The pipeline and every pipeline it is built on, nearest first. */
export function ancestors(view, id) {
  const out = [];
  const seen = new Set();
  let cur = id;
  while (cur && !seen.has(cur)) {
    seen.add(cur);
    out.push(cur);
    const p = view.pipelines.find((x) => x.id === cur);
    cur = p ? p.input : null;
  }
  return out;
}

/**
 * The links a table can read through: links whose "many" side is the table
 * or what it is built on, and one-to-one links from either side. Each comes
 * with the column here, the other table and its column. Links whose column
 * here is not among `columns` are left out.
 */
export function usableLinks(view, id, columns) {
  if (!view || !view.relationships) return [];
  const chain = ancestors(view, id);
  const have = new Set(columns.map((c) => c.toLowerCase()));
  const out = [];
  for (const r of view.relationships) {
    if (chain.includes(r.many) && have.has(r.many_column.toLowerCase())) {
      out.push({ link: r.id, reverse: false, here: r.many_column, other: r.one, otherColumn: r.one_column });
    } else if (r.kind === 'one_to_one' && chain.includes(r.one) && have.has(r.one_column.toLowerCase())) {
      out.push({ link: r.id, reverse: true, here: r.one_column, other: r.many, otherColumn: r.many_column });
    }
  }
  return out;
}

/**
 * Names for another table's columns in this table: the column's own name
 * when it is free, else "<table> <column>", then numbered. `taken` holds
 * the names in use, lower case, and gains the new ones.
 */
export function relatedNames(table, columns, taken) {
  const free = (name) => {
    let out = name;
    for (let i = 2; taken.has(out.toLowerCase()); i += 1) out = `${name} (${i})`;
    taken.add(out.toLowerCase());
    return out;
  };
  return columns.map((c) => (taken.has(c.toLowerCase()) ? free(`${table} ${c}`) : free(c)));
}

/**
 * Related columns steps for the fields used: `fields` maps a name to
 * { link, reverse, column }; names not in it are the table's own. One step
 * per link, in the order the links first appear.
 */
export function relatedSteps(used, fields) {
  const steps = new Map();
  for (const name of used) {
    const f = fields.get(name);
    if (!f) continue;
    const key = `${f.link}:${f.reverse ? 1 : 0}`;
    if (!steps.has(key)) {
      const step = { op: 'related', relationship: f.link, columns: [] };
      if (f.reverse) step.reverse = true;
      steps.set(key, step);
    }
    const step = steps.get(key);
    if (!step.columns.some((c) => c.as === name)) step.columns.push({ column: f.column, as: name });
  }
  return [...steps.values()];
}

/** The column pair to suggest for two tables: same name, an ID-like one first. */
export function suggestPair(left, right) {
  const lower = new Map(right.map((c) => [c.toLowerCase(), c]));
  const same = left.filter((c) => lower.has(c.toLowerCase()));
  const idLike = (c) => /(id|code|key|no)$/i.test(c);
  const pick = same.find(idLike) || same[0];
  return pick ? [pick, lower.get(pick.toLowerCase())] : [left[0] || '', right[0] || ''];
}

/** One line on how well two columns match, for the link form. */
export function checkText(r, many, one, oneColumn) {
  const rows = (n) => `${n.toLocaleString()} ${n === 1 ? 'row' : 'rows'}`;
  const parts = [`${r.matched_rows.toLocaleString()} of ${rows(r.many_rows)} of ${many} find a match in ${one}.`];
  if (r.repeated_keys > 0) {
    const n = r.repeated_keys;
    parts.push(
      `${n.toLocaleString()} ${n === 1 ? 'value' : 'values'} of ${oneColumn} ${n === 1 ? 'appears' : 'appear'} more than once in ${one}, so each row takes one of them, never both.`,
    );
  } else {
    parts.push(`Each value of ${oneColumn} appears once in ${one}.`);
  }
  return parts.join(' ');
}
