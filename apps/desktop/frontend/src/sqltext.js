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

/** Keywords that a table's or view's name follows. */
const TABLE_WORDS = ['from', 'join', 'into', 'update', 'table', 'describe', 'summarize', 'view'];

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
  while (start > 0 && /[\p{L}\p{M}\p{N}_]/u.test(text[start - 1])) start -= 1;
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

/** Whether a table's name goes at `pos`: right after FROM and the like, or
 * after a comma there. */
function wantsTable(text, pos) {
  if (!TABLE_WORDS.includes(keywordBefore(text, pos))) return false;
  const last = tokenize(text.slice(0, pos)).findLast((t) => t.kind !== 'ws' && t.kind !== 'comment');
  return last.text === ',' || TABLE_WORDS.includes(last.text.toLowerCase());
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

/** Ranks of a match: at the start of a name, of a word in it, or elsewhere. */
const AT_START = 0;
const AT_WORD = 1;
const INSIDE = 2;

/** How well `label` matches the typed text (see the ranks), or -1. */
export function matchRank(label, typed) {
  const name = label.toLowerCase();
  const low = typed.toLowerCase();
  if (name.startsWith(low)) return AT_START;
  let at = name.indexOf(low);
  if (at < 0) return -1;
  for (; at > 0; at = name.indexOf(low, at + 1)) {
    if (!/[\p{L}\p{M}\p{N}]/u.test(name[at - 1])) return AT_WORD;
  }
  return INSIDE;
}

/**
 * Completion choices for the word at `pos`, best first, at most `max`.
 * `ctx` = { tables: [{name, kind}], columns: Map(table -> [names]),
 * functions: [names] }. After FROM, JOIN, INTO, UPDATE or TABLE, tables
 * come first; elsewhere columns of the tables in the text come first.
 * After `name.`, only that table's columns are offered. With nothing
 * typed, only `force` (Ctrl+Space) offers tables and columns.
 *
 * Tables, columns and functions match on any part of their name, SQL's own
 * words on their start. A table or column whose name holds the text comes
 * before the functions, as there are many of those, and before SQL's words
 * where a table's name goes.
 */
export function suggest(text, pos, ctx, max = 12, force = false) {
  if (insideLiteral(text, pos)) return { start: pos, items: [] };
  const { start, prefix } = wordAt(text, pos);
  const low = prefix.toLowerCase();
  const column = (label) => ({ label, kind: 'column' });
  const answer = (choices, ranks) => {
    const seen = new Set();
    const items = [];
    for (const { list, rank } of ranks) {
      for (const item of choices[list]) {
        const name = item.label.toLowerCase();
        if (seen.has(name) || (low && name === low) || matchRank(name, low) !== rank) continue;
        seen.add(name);
        items.push(item);
      }
    }
    return { start, items: items.slice(0, max) };
  };
  const at = (list, ...ranks) => ranks.map((rank) => ({ list, rank }));

  // `sales.` offers the columns of sales only.
  if (text[start - 1] === '.') {
    const { prefix: owner } = wordAt(text, start - 1);
    const names = (ctx.columns.get(owner.toLowerCase()) || []).map(column);
    return answer({ names }, at('names', AT_START, AT_WORD, INSIDE));
  }
  if (!prefix && !force) return { start, items: [] };
  const tableNames = new Set(ctx.tables.map((t) => t.name.toLowerCase()));
  const tables = ctx.tables.map((t) => ({ label: t.name, kind: t.kind || 'table' }));
  const columns = [...(ctx.always || []), ...tablesIn(text, tableNames).flatMap((t) => ctx.columns.get(t) || [])].map(column);
  const tableFirst = TABLE_WORDS.includes(keywordBefore(text, start));
  const choices = {
    names: tableFirst ? [...tables, ...columns] : [...columns, ...tables],
    words: prefix ? (ctx.keywords || KEYWORDS).map((k) => ({ label: k.toUpperCase(), kind: 'keyword' })) : [],
    functions: prefix ? ctx.functions.map((f) => ({ label: f, kind: 'function' })) : [],
  };
  // A word typed in full wants nothing more than longer names of it.
  const done = Object.values(choices).some((list) => list.some((item) => item.label.toLowerCase() === low));
  const ranks = done
    ? [...at('names', AT_START), ...at('words', AT_START), ...at('functions', AT_START)]
    : [
        ...at('names', ...(wantsTable(text, start) ? [AT_START, AT_WORD, INSIDE] : [AT_START])),
        ...at('words', AT_START),
        ...at('names', AT_WORD, INSIDE),
        ...at('functions', AT_START, AT_WORD, INSIDE),
      ];
  return answer(choices, ranks);
}

/** Longest `CASE ... END` that Tidy up leaves on one line, in letters. */
const SHORT_CASE = 60;

/**
 * What Tidy up does with each `CASE` that goes over several lines: a map
 * from a token's index to 'case', 'part' (its WHEN and ELSE) or 'end'. A
 * short CASE stays on its line, unless it is inside another, holds one, or
 * holds a query or a line comment. One without its END is left as it is.
 */
function spreadCases(tokens, solid) {
  const roles = new Map();
  const open = [];
  let letters = 0;
  solid.forEach((k, n) => {
    const word = tokens[k].kind === 'word' && tokens[solid[n - 1]]?.text !== '.' ? tokens[k].text.toLowerCase() : '';
    const now = open[open.length - 1];
    if (word === 'case') {
      if (now) now.spread = true;
      open.push({ at: k, parts: [], from: letters, spread: Boolean(now) });
    } else if (now && (word === 'when' || word === 'else')) {
      now.parts.push(k);
    } else if (now && word === 'select') {
      now.spread = true;
    } else if (now && word === 'end') {
      open.pop();
      const noted = tokens.slice(now.at, k).some((t) => t.kind === 'comment' && t.text.startsWith('--'));
      if (now.spread || noted || letters - now.from > SHORT_CASE) {
        roles.set(now.at, 'case').set(k, 'end');
        now.parts.forEach((p) => roles.set(p, 'part'));
      }
    }
    letters += tokens[k].text.length;
  });
  return roles;
}

/**
 * Tidies a statement: keywords in capitals, each main clause on its own
 * line, and a long or nested CASE over several lines. Strings, quoted names
 * and comments are left exactly as typed.
 */
export function formatSql(text) {
  const tokens = tokenize(text.trim());
  const solid = [...tokens.keys()].filter((k) => tokens[k].kind !== 'ws' && tokens[k].kind !== 'comment');
  const place = new Map(solid.map((k, n) => [k, n]));
  const isWord = (k, w) => k !== undefined && tokens[k].kind === 'word' && tokens[k].text.toLowerCase() === w;
  const clauseAt = (k) => (place.has(k) ? CLAUSES.find((c) => c.every((w, j) => isWord(solid[place.get(k) + j], w)))?.length || 0 : 0);
  const roles = spreadCases(tokens, solid);

  let out = '';
  /** How far a new line is indented, and the brackets and CASEs around it. */
  let level = 0;
  const around = [];
  const newLine = (to) => {
    out = out.replace(/[ \t]+$/, '');
    if (out && !out.endsWith('\n')) out += '\n';
    out += '  '.repeat(to);
  };
  let skip = 0;
  tokens.forEach((t, k) => {
    if (t.kind === 'ws') {
      if (t.text.includes('\n') && out && !out.endsWith('\n') && tokens[k - 1]?.kind === 'comment') out += '\n';
      else if (out && !out.endsWith(' ') && !out.endsWith('\n') && !out.endsWith('(')) out += ' ';
      return;
    }
    if (t.text === '(') {
      around.push({ bracket: true, level, clauses: false });
      level += 1;
    }
    if (t.text === ')') {
      const from = around.findLastIndex((a) => a.bracket);
      if (from >= 0) level = around.splice(from)[0].level;
      out = out.replace(/ $/, '');
    }
    if ((t.text === ',' || t.text === ';' || t.text === '.') && out.endsWith(' ')) out = out.slice(0, -1);
    const inside = around[around.length - 1];
    const n = skip ? 0 : clauseAt(k);
    if (n && out.trim()) {
      newLine(level);
      if (inside) inside.clauses = true;
    }
    if (n) skip = n;
    if (skip) skip -= 1;
    const role = roles.get(k);
    if (role === 'case') {
      // Under the clause it belongs to, but not further in than its bracket.
      const base = !out || (inside?.bracket && !inside.clauses) ? level : level + 1;
      if (out) newLine(base);
      around.push({ bracket: false, level, base });
      level = base + 1;
    } else if (role === 'part') {
      newLine(level);
    } else if (role === 'end') {
      const from = around.findLastIndex((a) => !a.bracket);
      // None when a bracket was closed too early.
      if (from >= 0) {
        const [own] = around.splice(from);
        newLine(own.base);
        level = own.level;
      }
    }
    if (t.kind === 'word' && KEYWORD_SET.has(t.text.toLowerCase())) {
      const after = nextSolid(tokens, k + 1);
      // A keyword that is also a function, like left( or replace(, stays as typed.
      out += after && after.text === '(' && FUNCTION_WORDS.has(t.text.toLowerCase()) ? t.text : t.text.toUpperCase();
    } else {
      out += t.text;
    }
  });
  return out.replace(/[ \t]+\n/g, '\n').trim();
}

/**
 * Cuts coloured tokens where the matches of a search begin and end, and
 * gives each piece the number of the match it is in (`found`, else -1).
 * `matches` ({start, end}) are in order and don't overlap.
 */
export function cutAtMatches(parts, matches) {
  if (!matches.length) return parts.map((p) => ({ ...p, found: -1 }));
  const out = [];
  let m = 0;
  for (const part of parts) {
    const end = part.start + part.text.length;
    let at = part.start;
    while (at < end) {
      while (m < matches.length && matches[m].end <= at) m += 1;
      const match = matches[m];
      const inside = Boolean(match) && match.start <= at;
      const to = Math.min(end, match ? (inside ? match.end : match.start) : end);
      out.push({ ...part, text: part.text.slice(at - part.start, to - part.start), start: at, found: inside ? m : -1 });
      at = to;
    }
  }
  return out;
}

/** `text` with every match replaced by `by`, from the first match to the
 * last: { start, end, text } to put in its place. */
export function replaceMatches(text, matches, by) {
  const start = matches[0].start;
  const end = matches[matches.length - 1].end;
  const kept = matches.slice(1).map((m, i) => text.slice(matches[i].end, m.start));
  return { start, end, text: [by, ...kept.map((k) => k + by)].join('') };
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
