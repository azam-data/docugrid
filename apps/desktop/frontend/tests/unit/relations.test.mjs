// Unit tests for table links (part 4b-7d). Run with `node --test tests/unit`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ancestors, checkText, relatedNames, relatedSteps, suggestPair, usableLinks } from '../../src/relations.js';

const view = {
  pipelines: [
    { id: 'p1', input: 'src1' },
    { id: 'p2', input: 'src2' },
    { id: 'v1', input: 'p1' },
    { id: 'p3', input: 'src3' },
  ],
  relationships: [
    { id: 'link1', many: 'p1', many_column: 'Cust', one: 'p2', one_column: 'Id', kind: 'one_to_many' },
    { id: 'link2', many: 'p3', many_column: 'Id', one: 'p2', one_column: 'Id', kind: 'one_to_one' },
    { id: 'link3', many: 'p1', many_column: 'Gone', one: 'p3', one_column: 'X', kind: 'one_to_many' },
  ],
};

test('a view reads the links of the table it is built on', () => {
  assert.deepEqual(ancestors(view, 'v1'), ['v1', 'p1', 'src1']);
  const links = usableLinks(view, 'v1', ['cust', 'Amount']);
  assert.deepEqual(links, [{ link: 'link1', reverse: false, here: 'Cust', other: 'p2', otherColumn: 'Id' }]);
});

test('one-to-one links read both ways, one-to-many only from the many side', () => {
  const fromOne = usableLinks(view, 'p2', ['Id', 'Region']);
  assert.deepEqual(fromOne, [{ link: 'link2', reverse: true, here: 'Id', other: 'p3', otherColumn: 'Id' }]);
  assert.deepEqual(usableLinks({ pipelines: [] }, 'p1', ['Cust']), []);
});

test('linked columns keep their names unless taken', () => {
  const taken = new Set(['region', 'amount']);
  assert.deepEqual(relatedNames('Customers', ['Region', 'Name', 'name'], taken), ['Customers Region', 'Name', 'Customers name']);
  assert.ok(taken.has('customers region'));
});

test('one Related columns step per link, with each field once', () => {
  const fields = new Map([
    ['Region', { link: 'link1', reverse: false, column: 'Region' }],
    ['Customers Name', { link: 'link1', reverse: false, column: 'Name' }],
    ['Size', { link: 'link2', reverse: true, column: 'Size' }],
  ]);
  const steps = relatedSteps(['Amount', 'Region', 'Size', 'Region', 'Customers Name'], fields);
  assert.deepEqual(steps, [
    { op: 'related', relationship: 'link1', columns: [{ column: 'Region', as: 'Region' }, { column: 'Name', as: 'Customers Name' }] },
    { op: 'related', relationship: 'link2', reverse: true, columns: [{ column: 'Size', as: 'Size' }] },
  ]);
  assert.deepEqual(relatedSteps(['Amount'], fields), []);
});

test('the suggested pair is a shared, ID-like column', () => {
  assert.deepEqual(suggestPair(['Name', 'CustomerID', 'Amount'], ['customerid', 'Name']), ['CustomerID', 'customerid']);
  assert.deepEqual(suggestPair(['Branch'], ['branch', 'Head']), ['Branch', 'branch']);
  assert.deepEqual(suggestPair(['A'], ['B']), ['A', 'B']);
});

test('the match line counts rows and repeated values', () => {
  const r = { many_rows: 4, matched_rows: 3, one_keys: 2, repeated_keys: 1 };
  assert.equal(
    checkText(r, 'Sales', 'Customers', 'Id'),
    '3 of 4 rows of Sales find a match in Customers. 1 value of Id appears more than once in Customers, so each row takes one of them, never both.',
  );
  assert.match(checkText({ ...r, repeated_keys: 0 }, 'Sales', 'Customers', 'Id'), /Each value of Id appears once in Customers\.$/);
});
