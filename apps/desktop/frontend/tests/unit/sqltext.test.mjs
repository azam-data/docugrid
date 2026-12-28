// Unit tests for the SQL editor's text helpers. Run with `node --test tests/unit`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { classify, cutAtMatches, errorPosition, formatSql, insideLiteral, matchRank, offsetOf, replaceMatches, suggest, tokenize } from '../../src/sqltext.js';

test('tokens join back to the exact text', () => {
  for (const s of ["select 'it''s', \"a b\" from t -- note\nwhere x >= 1.5e-3", "/* open", "'open", 'a.b::int $1 ?2']) {
    assert.equal(tokenize(s).map((t) => t.text).join(''), s);
  }
});

test('colours keywords, functions, tables, strings, numbers and comments', () => {
  const got = classify("SELECT sum(amount), 'x' FROM sales -- c\nWHERE n > 2", new Set(['sales']), new Set(['sum']))
    .filter((t) => t.cls)
    .map((t) => `${t.cls}:${t.text}`);
  assert.deepEqual(got, ['kw:SELECT', 'fn:sum', 'op:(', 'op:)', 'op:,', "str:'x'", 'kw:FROM', 'table:sales', 'comment:-- c', 'kw:WHERE', 'op:>', 'num:2']);
});

test('knows when the caret is inside a string or comment', () => {
  assert.equal(insideLiteral("select 'abc", 11), true);
  assert.equal(insideLiteral("select 'abc' ", 13), false);
  assert.equal(insideLiteral('select 1 -- ab', 14), true);
  assert.equal(insideLiteral('select ab', 9), false);
});

const ctx = {
  tables: [{ name: 'sales', kind: 'table' }, { name: 'loans', kind: 'view' }],
  columns: new Map([['sales', ['Branch', 'Amount']], ['loans', ['Loan_id']]]),
  functions: ['sum', 'substring', 'strftime'],
};

test('offers tables first after FROM', () => {
  const s = 'select * from sa';
  const r = suggest(s, s.length, ctx);
  assert.equal(r.start, 14);
  assert.deepEqual(r.items[0], { label: 'sales', kind: 'table' });
});

test('offers columns of tables in the text, then keywords and functions', () => {
  const s = 'select B from sales';
  const r = suggest(s, 8, ctx);
  assert.equal(r.items[0].label, 'Branch');
  assert.ok(r.items.some((x) => x.label === 'BETWEEN' && x.kind === 'keyword'));
  const f = suggest('select su', 9, ctx).items.map((x) => x.label);
  assert.ok(f.includes('sum') && f.includes('substring') && f.includes('SUMMARIZE'));
});

test('after a dot, offers only that table’s columns', () => {
  const s = 'select sales. from sales';
  const r = suggest(s, 13, ctx);
  assert.deepEqual(r.items.map((x) => x.label), ['Branch', 'Amount']);
});

test('Ctrl+Space with nothing typed offers tables after FROM', () => {
  assert.deepEqual(suggest('select * from ', 14, ctx).items, []);
  assert.deepEqual(suggest('select * from ', 14, ctx, 12, true).items.map((x) => x.label), ['sales', 'loans']);
});

test('offers nothing inside a string', () => {
  assert.deepEqual(suggest("select 'sa", 10, ctx).items, []);
});

test('tidies a query without touching strings', () => {
  assert.equal(
    formatSql("select branch, sum(amount) as total from sales where note = 'from x' group by branch order by total desc limit 5"),
    "SELECT branch, sum(amount) AS total\nFROM sales\nWHERE note = 'from x'\nGROUP BY branch\nORDER BY total DESC\nLIMIT 5",
  );
  assert.equal(formatSql('select * from a left join b on a.id = b.id'), 'SELECT *\nFROM a\nLEFT JOIN b ON a.id = b.id');
  assert.equal(formatSql('select left(name, 2) from t'), 'SELECT left(name, 2)\nFROM t');
  assert.equal(formatSql('select 1 -- one\nfrom t'), 'SELECT 1 -- one\nFROM t');
  assert.equal(formatSql('select * from (select a from t where b in (1, 2))'), 'SELECT *\nFROM (\n  SELECT a\n  FROM t\n  WHERE b IN (1, 2))');
});

test('finds where an error points', () => {
  assert.deepEqual(errorPosition('sql parser error: Expected end of statement, found: x at Line: 2, Column: 7'), { line: 2, col: 7 });
  assert.deepEqual(errorPosition('Binder Error: ... LINE 3: select'), { line: 3, col: 1 });
  assert.equal(errorPosition('Something else'), null);
  assert.equal(offsetOf('ab\ncdef', { line: 2, col: 3 }), 5);
  assert.equal(offsetOf('ab', { line: 9, col: 9 }), 2);
});

test('ranks a match by where it is in the name', () => {
  assert.equal(matchRank('Branch', 'br'), 0);
  assert.equal(matchRank('Sub_branch', 'br'), 1);
  assert.equal(matchRank('Embraer branch', 'br'), 1);
  assert.equal(matchRank('Embraer', 'br'), 2);
  assert.equal(matchRank('Amount', 'br'), -1);
  assert.equal(matchRank('ঋণের পরিমাণ', 'পরি'), 1);
});

test('suggestions match any part of a name', () => {
  const ctx = {
    tables: [{ name: 'q3_sales', kind: 'table' }],
    columns: new Map([['q3_sales', ['Net amount', 'Amount', 'Outdated', 'Due date', 'শাখা']]]),
    functions: ['date_add', 'to_date', 'sum'],
  };
  const labels = (typed) => suggest(`select ${typed} from q3_sales`, 7 + typed.length, ctx).items.map((x) => x.label);
  assert.deepEqual(labels('am'), ['Amount', 'Net amount']);
  // Names before the many functions; SQL's own words only by their start.
  assert.deepEqual(labels('dat'), ['DATE', 'Due date', 'Outdated', 'date_add', 'to_date']);
  assert.deepEqual(labels('খা'), ['শাখা']);
  assert.deepEqual(suggest('select * from sal', 17, ctx).items.map((x) => x.label), ['q3_sales']);
  // Where a table goes, its name comes before SQL's words; after it, not.
  assert.deepEqual(suggest('select * from al', 16, ctx).items.slice(0, 2).map((x) => x.label), ['q3_sales', 'ALL']);
  assert.equal(suggest('select * from q3_sales al', 25, ctx).items[0].label, 'ALL');
  // A finished word asks for nothing more than longer names of it.
  assert.deepEqual(labels('date'), ['date_add']);
  assert.deepEqual(suggest('select q3_sales.date', 20, ctx).items.map((x) => x.label), ['Due date', 'Outdated']);
});

test('tidies a long or nested CASE over several lines', () => {
  const tidy = [
    'SELECT branch,',
    '  CASE',
    '    WHEN amount > 100 THEN',
    '      CASE',
    "        WHEN branch = 'Dhaka' THEN 'big'",
    "        ELSE 'other'",
    '      END',
    "    ELSE 'small'",
    '  END AS size, amount',
    'FROM sales',
  ].join('\n');
  assert.equal(formatSql("select branch, case when amount > 100 then case when branch = 'Dhaka' then 'big' else 'other' end else 'small' end as size, amount from sales"), tidy);
  assert.equal(formatSql(tidy), tidy);
  // A short one stays on its line.
  assert.equal(formatSql('select case when a then 1 else 2 end as x from t'), 'SELECT CASE WHEN a THEN 1 ELSE 2 END AS x\nFROM t');
  assert.equal(
    formatSql("select sum(case when branch = 'Dhaka' and amount > 100000 and status = 'ok' then amount else 0 end) as t from s"),
    "SELECT sum(\n  CASE\n    WHEN branch = 'Dhaka' AND amount > 100000 AND status = 'ok' THEN amount\n    ELSE 0\n  END) AS t\nFROM s",
  );
  assert.equal(formatSql('select case when a then 1 -- why\nelse 2 end from t'), 'SELECT\n  CASE\n    WHEN a THEN 1 -- why\n    ELSE 2\n  END\nFROM t');
});

test('tidies unfinished text without losing any of it', () => {
  const letters = (s) => s.toLowerCase().replace(/\s/g, '');
  for (const s of ['select (case when a then case when b then 1 end) end', 'case when a', 'end end )) from t', 'select t.end, case when x then (select 1']) {
    assert.equal(letters(formatSql(s)), letters(s));
  }
});

test('cuts the coloured text at the matches of a search', () => {
  const matches = [{ start: 2, end: 5 }, { start: 5, end: 8 }];
  const parts = cutAtMatches(classify('select a_b'), matches);
  assert.equal(parts.map((p) => p.text).join(''), 'select a_b');
  assert.deepEqual(parts.map((p) => [p.text, p.found]), [['se', -1], ['lec', 0], ['t', 1], [' ', 1], ['a', 1], ['_b', -1]]);
  assert.deepEqual(cutAtMatches(classify('a b'), []).map((p) => p.found), [-1, -1, -1]);
});

test('replaces every match in one piece', () => {
  const text = 'a, xa, b';
  const all = replaceMatches(text, [{ start: 0, end: 1 }, { start: 4, end: 5 }], 'cd');
  assert.deepEqual(all, { start: 0, end: 5, text: 'cd, xcd' });
  assert.equal(replaceMatches(text, [{ start: 4, end: 5 }], '').text, '');
});

test('the Steps Editor colours its own words and offers the view columns', () => {
  const words = new Set(['filter', 'add', 'column']);
  const parts = classify('FILTER Amount > 1', new Set(), new Set(), words);
  assert.equal(parts.find((t) => t.text === 'FILTER').cls, 'kw');
  // SQL words that are not step words stay plain there.
  assert.equal(classify('where', new Set(), new Set(), words)[0].cls, '');
  const ctx = { tables: [{ name: 'branches', kind: 'view' }], columns: new Map(), functions: ['SUM'], keywords: ['filter', 'fill'], always: ['Amount', 'Fiscal year'] };
  const got = suggest('FILTER Am', 9, ctx).items.map((x) => x.label);
  assert.deepEqual(got, ['Amount']);
  const fi = suggest('Fi', 2, ctx).items.map((x) => x.label);
  assert.deepEqual(fi, ['Fiscal year', 'FILTER', 'FILL']);
});
