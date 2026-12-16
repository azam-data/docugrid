// SQL text helpers for the SQL editor (part 4b-7): colours, completion
// words, a tidy-up formatter and error positions. Plain functions with no
// page access, so they run in unit tests. Nothing here decides what SQL may
// do: every statement is still checked in Rust before the data engine runs it.

/** Words coloured as SQL keywords and offered by completion. */
export const KEYWORDS = [
  'all', 'alter', 'and', 'anti', 'any', 'as', 'asc', 'asof', 'between', 'by', 'case', 'cast', 'column', 'create',
  'cross', 'cube', 'delete', 'desc', 'describe', 'distinct', 'drop', 'else', 'end', 'except', 'exclude', 'exists',
  'false', 'filter', 'first', 'following', 'for', 'from', 'full', 'group', 'grouping', 'having', 'if', 'ilike', 'in',
  'inner', 'insert', 'intersect', 'interval', 'into', 'is', 'join', 'last', 'lateral', 'left', 'like', 'limit', 'natural',
  'not', 'null', 'nulls', 'offset', 'on', 'or', 'order', 'outer', 'over', 'partition', 'positional', 'preceding',
  'qualify', 'range', 'recursive', 'rename', 'replace', 'right', 'rollup', 'row', 'rows', 'select', 'semi', 'set',
  'similar', 'summarize', 'table', 'then', 'to', 'true', 'try_cast', 'unbounded', 'union', 'unpivot', 'pivot',
  'update', 'using', 'values', 'view', 'when', 'where', 'window', 'with', 'within', 'add', 'current', 'type',
  'bigint', 'boolean', 'date', 'decimal', 'double', 'float', 'integer', 'smallint', 'text', 'time', 'timestamp',
  'varchar', 'hugeint',
];

const KEYWORD_SET = new Set(KEYWORDS);

/** Keywords that are also function names. */
const FUNCTION_WORDS = new Set(['left', 'right', 'replace', 'if', 'range', 'date', 'time', 'timestamp', 'first', 'last', 'grouping', 'any', 'filter']);

/** Clauses the formatter starts on a new line. Longest first. */
const CLAUSES = [
  ['union', 'all'], ['group', 'by'], ['order', 'by'], ['partition', 'by'], ['left', 'join'], ['right', 'join'],
  ['full', 'join'], ['inner', 'join'], ['cross', 'join'], ['anti', 'join'], ['semi', 'join'], ['insert', 'into'],
  ['select'], ['from'], ['where'], ['having'], ['qualify'], ['limit'], ['offset'], ['join'], ['union'], ['except'],
  ['intersect'], ['values'], ['set'], ['with'], ['window'],
];

/**
 * Splits SQL into tokens that, joined, give back the text exactly.
 * Kinds: ws, comment, str, ident (a "quoted" name), num, word, op, param.
 * An unclosed string or comment runs to the end of the text.
 */
export function tokenize(text) {
  const out = [];
  let i = 0;
  const n = text.length;
  const push = (kind, end, open = false) => {
    out.push({ kind, text: text.slice(i, end), start: i, open });
    i = end;
  };
  while (i < n) {
    const c = text[i];
    const next = text[i + 1];
    if (/\s/.test(c)) {
      let j = i + 1;
      while (j < n && /\s/.test(text[j])) j += 1;
      push('ws', j);
    } else if (c === '-' && next === '-') {
      const j = text.indexOf('\n', i);
      push('comment', j < 0 ? n : j, j < 0);
    } else if (c === '/' && next === '*') {
      const j = text.indexOf('*/', i + 2);
      push('comment', j < 0 ? n : j + 2, j < 0);
    } else if (c === "'" || c === '"') {
      let j = i + 1;
      let open = true;
      while (j < n) {
        if (text[j] === c) {
          if (text[j + 1] === c) {
            j += 2;
            continue;
          }
          j += 1;
          open = false;
          break;
        }
        j += 1;
      }
      push(c === "'" ? 'str' : 'ident', j, open);
    } else if (/[0-9]/.test(c) || (c === '.' && /[0-9]/.test(next || ''))) {
      let j = i + 1;
      while (j < n && /[0-9._eE]/.test(text[j])) {
        if ((text[j] === 'e' || text[j] === 'E') && (text[j + 1] === '-' || text[j + 1] === '+')) j += 1;
        j += 1;
      }
      push('num', j);
    } else if (/[A-Za-z_\u0080-￿]/.test(c)) {
      let j = i + 1;
      while (j < n && /[A-Za-z0-9_$\u0080-￿]/.test(text[j])) j += 1;
      push('word', j);
    } else if ((c === '$' || c === '?') && /[0-9A-Za-z_]/.test(next || '')) {
      let j = i + 1;
      while (j < n && /[0-9A-Za-z_]/.test(text[j])) j += 1;
      push('param', j);
    } else {
      push('op', i + 1);
    }
  }
  return out;
}

/** The next token that is not space or a comment, from index `k` on. */
function nextSolid(tokens, k) {
  for (let j = k; j < tokens.length; j += 1) {
    if (tokens[j].kind !== 'ws' && tokens[j].kind !== 'comment') return tokens[j];
  }
  return null;
}

/**
 * Tokens with a colour class: kw, fn, table, col, str, num, comment, ident,
 * op, param, or '' for plain text. `names` holds known table and view names
 * (lower case); `functions` holds callable function names (lower case).
 */
export function classify(text, names = new Set(), functions = new Set(), keywords = KEYWORD_SET) {
  const tokens = tokenize(text);
  return tokens.map((t, k) => {
    if (t.kind !== 'word') return { ...t, cls: t.kind === 'ws' ? '' : t.kind };
    const low = t.text.toLowerCase();
    const after = nextSolid(tokens, k + 1);
    const call = after && after.text === '(';
    if (call && functions.has(low)) return { ...t, cls: 'fn' };
    if (keywords.has(low)) return { ...t, cls: 'kw' };
    if (names.has(low)) return { ...t, cls: 'table' };
    if (call) return { ...t, cls: 'fn' };
    return { ...t, cls: '' };
  });
}

/** The word being typed at `pos`: where it starts and what is typed so far. */
export function wordAt(text, pos) {
  let start = pos;
  while (start > 0 && /[A-Za-z0-9_]/.test(text[start - 1])) start -= 1;
  return { start, prefix: text.slice(start, pos) };
}

/** Whether `pos` sits inside a string, quoted name or comment. */
export function insideLiteral(text, pos) {
  for (const t of tokenize(text)) {
    const end = t.start + t.text.length;
    if (t.start >= pos) return false;
    if (end < pos) continue;
    if (t.kind !== 'comment' && t.kind !== 'str' && t.kind !== 'ident') return false;
    return end > pos || t.open;
  }
  return false;
}

/** The keyword before position `pos`, lower case, ignoring the word typed. */
function keywordBefore(text, pos) {
  const tokens = tokenize(text.slice(0, pos)).filter((t) => t.kind !== 'ws' && t.kind !== 'comment');
  for (let k = tokens.length - 1; k >= 0; k -= 1) {
    const low = tokens[k].text.toLowerCase();
    if (tokens[k].kind === 'word' && KEYWORD_SET.has(low)) return low;
    if (tokens[k].text === ',' || tokens[k].kind === 'word' || tokens[k].text === '.') continue;
    return null;
  }
  return null;
}

/** Table and view names written in the text (lower case), in order. */
export function tablesIn(text, names) {
  const seen = [];
  for (const t of tokenize(text)) {
    const low = t.text.toLowerCase();
    if (t.kind === 'word' && names.has(low) && !seen.includes(low)) seen.push(low);
  }
  return seen;
}

/**
 * Completion choices for the word at `pos`, best first, at most `max`.
 * `ctx` = { tables: [{name, kind}], columns: Map(table -> [names]),
 * functions: [names] }. After FROM, JOIN, INTO, UPDATE or TABLE, tables
 * come first; elsewhere columns of the tables in the text come first.
 * After `name.`, only that table's columns are offered. With nothing
 * typed, only `force` (Ctrl+Space) offers tables and columns.
 */
export function suggest(text, pos, ctx, max = 12, force = false) {
  if (insideLiteral(text, pos)) return { start: pos, items: [] };
  const { start, prefix } = wordAt(text, pos);
  const low = prefix.toLowerCase();
  const tableNames = new Set(ctx.tables.map((t) => t.name.toLowerCase()));
  const items = [];
  const add = (label, kind) => {
    if (items.some((x) => x.label.toLowerCase() === label.toLowerCase())) return;
    if (!label.toLowerCase().startsWith(low) || (low && label.toLowerCase() === low)) return;
    items.push({ label, kind });
  };
  // `sales.` offers the columns of sales only.
  if (text[start - 1] === '.') {
    const { prefix: owner } = wordAt(text, start - 1);
    const cols = ctx.columns.get(owner.toLowerCase());
    if (cols) for (const c of cols) add(c, 'column');
    return { start, items: items.slice(0, max) };
  }
  if (!prefix && !force) return { start, items: [] };
  const kw = keywordBefore(text, start);
  const tableFirst = ['from', 'join', 'into', 'update', 'table', 'describe', 'summarize', 'view'].includes(kw);
  const tables = () => ctx.tables.forEach((t) => add(t.name, t.kind || 'table'));
  const columns = () => {
    for (const c of ctx.always || []) add(c, 'column');
    for (const t of tablesIn(text, tableNames)) for (const c of ctx.columns.get(t) || []) add(c, 'column');
  };
  if (tableFirst) {
    tables();
    columns();
  } else {
    columns();
    tables();
  }
  if (prefix) {
    for (const k of ctx.keywords || KEYWORDS) add(k.toUpperCase(), 'keyword');
    for (const f of ctx.functions) add(f, 'function');
  }
  return { start, items: items.slice(0, max) };
}

/**
 * Tidies a statement: keywords in capitals, each main clause on its own
 * line. Strings, quoted names and comments are left exactly as typed.
 */
export function formatSql(text) {
  const tokens = tokenize(text.trim());
  const words = tokens.map((t) => (t.kind === 'word' ? t.text.toLowerCase() : null));
  let out = '';
  let depth = 0;
  const solid = [];
  tokens.forEach((t, k) => {
    if (t.kind !== 'ws' && t.kind !== 'comment') solid.push(k);
  });
  const clauseAt = (k) => {
    if (tokens[k].kind !== 'word') return 0;
    const pos = solid.indexOf(k);
    for (const c of CLAUSES) {
      if (c.every((w, j) => pos + j < solid.length && words[solid[pos + j]] === w)) return c.length;
    }
    return 0;
  };
  let skip = 0;
  for (let k = 0; k < tokens.length; k += 1) {
    const t = tokens[k];
    if (t.kind === 'ws') {
      if (t.text.includes('\n') && out && !out.endsWith('\n') && tokens[k - 1]?.kind === 'comment') out += '\n';
      else if (out && !out.endsWith(' ') && !out.endsWith('\n') && !out.endsWith('(')) out += ' ';
      continue;
    }
    if (t.text === '(') depth += 1;
    if (t.text === ')') {
      depth = Math.max(0, depth - 1);
      out = out.replace(/ $/, '');
    }
    if ((t.text === ',' || t.text === ';' || t.text === '.') && out.endsWith(' ')) out = out.slice(0, -1);
    const n = skip ? 0 : clauseAt(k);
    if (n && out.trim()) {
      out = out.replace(/[ \t]+$/, '');
      out = `${out.endsWith('\n') ? out : `${out}\n`}${'  '.repeat(depth)}`;
    }
    if (n) skip = n;
    if (skip) skip -= 1;
    if (t.kind === 'word' && KEYWORD_SET.has(t.text.toLowerCase())) {
      const after = nextSolid(tokens, k + 1);
      // A keyword that is also a function, like left( or replace(, stays as typed.
      out += after && after.text === '(' && FUNCTION_WORDS.has(t.text.toLowerCase()) ? t.text : t.text.toUpperCase();
    } else {
      out += t.text;
    }
  }
  return out.replace(/[ \t]+\n/g, '\n').trim();
}

/**
 * Where an error message points, if it says: "Line: 2, Column: 7" (our
 * parser) or "LINE 2:" (the data engine). Returns {line, col} counted from 1,
 * or null.
 */
export function errorPosition(message) {
  if (!message) return null;
  let m = /Line:\s*(\d+),\s*Column:\s*(\d+)/i.exec(message);
  if (m) return { line: Number(m[1]), col: Number(m[2]) };
  m = /\bLINE\s+(\d+):/.exec(message);
  if (m) return { line: Number(m[1]), col: 1 };
  return null;
}

/** The text offset of a {line, col} position, clamped to the text. */
export function offsetOf(text, { line, col }) {
  const lines = text.split('\n');
  const l = Math.min(Math.max(1, line), lines.length);
  let at = 0;
  for (let k = 0; k < l - 1; k += 1) at += lines[k].length + 1;
  return at + Math.min(Math.max(1, col), lines[l - 1].length + 1) - 1;
}

/** Adds a run to the front of the history: newest first, no repeats, at most `max`. */
export function remember(history, sql, max = 30) {
  const s = sql.trim();
  if (!s) return history;
  return [s, ...history.filter((x) => x !== s)].slice(0, max);
}
