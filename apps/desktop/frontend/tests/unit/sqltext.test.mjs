// Unit tests for the SQL editor's text helpers. Run with `node --test tests/unit`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { classify, errorPosition, formatSql, insideLiteral, offsetOf, remember, suggest, tokenize } from '../../src/sqltext.js';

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

test('history keeps the newest first without repeats', () => {
  let h = [];
  h = remember(h, 'select 1');
  h = remember(h, 'select 2');
  h = remember(h, ' select 1 ');
  h = remember(h, '   ');
  assert.deepEqual(h, ['select 1', 'select 2']);
  assert.equal(remember(Array.from({ length: 40 }, (_, i) => `q${i}`), 'new').length, 30);
});

test('the Advanced Editor colours its own words and offers the view columns', () => {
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
