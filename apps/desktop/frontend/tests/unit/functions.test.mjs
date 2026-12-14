import { test } from 'node:test';
import assert from 'node:assert/strict';
import { FUNCTIONS, BY_GROUP, MAIN_GROUPS, MORE_GROUPS, formulaContext, argumentSlot, matchingNames, syntaxText } from '../../src/functions.js';

test('every engine function is listed once, in an Excel group', () => {
  assert.equal(FUNCTIONS.size, 497);
  let n = 0;
  for (const g of [...MAIN_GROUPS, ...MORE_GROUPS]) n += BY_GROUP.get(g).length;
  assert.equal(n, 497);
  assert.equal(FUNCTIONS.get('VLOOKUP').group, 'Lookup & Reference');
  assert.equal(FUNCTIONS.get('PMT').group, 'Financial');
  assert.equal(syntaxText(FUNCTIONS.get('ROUND')), 'ROUND(number, num_digits)');
  assert.equal(syntaxText(FUNCTIONS.get('TODAY')), 'TODAY()');
});

test('the caret finds the innermost known call and its argument', () => {
  assert.deepEqual(formulaContext('=VLOOKUP(A1,').call, { name: 'VLOOKUP', index: 1 });
  assert.deepEqual(formulaContext('=IF(SUM(A1:A3)>2,"a,b",').call, { name: 'IF', index: 2 });
  assert.deepEqual(formulaContext('=IF(SUM(A1,').call, { name: 'SUM', index: 1 });
  assert.deepEqual(formulaContext("=SUM('My, sheet'!A1,").call, { name: 'SUM', index: 1 });
  assert.deepEqual(formulaContext('=INDEX({1,2,3},').call, { name: 'INDEX', index: 1 });
  assert.deepEqual(formulaContext('=_xlfn.XLOOKUP(').call, { name: 'XLOOKUP', index: 0 });
  assert.equal(formulaContext('=SUM(1,2)').call, null);
  assert.equal(formulaContext('SUM(').call, null);
  assert.equal(formulaContext('=NOSUCH(').call, null);
  // The caret, not the end, decides.
  assert.deepEqual(formulaContext('=ROUND(A1, 2)', 8).call, { name: 'ROUND', index: 0 });
});

test('a name being typed is offered, shortest first', () => {
  assert.equal(formulaContext('=1+vlo').typing, 'VLO');
  assert.equal(formulaContext('=A1').typing, 'A1');
  assert.equal(formulaContext('=Sheet1!A').typing, '');
  assert.deepEqual(matchingNames('VLO'), ['VLOOKUP']);
  assert.equal(matchingNames('SUM')[0], 'SUM');
  assert.ok(matchingNames('S').length <= 8);
  assert.deepEqual(matchingNames(''), []);
});

test('repeating arguments map back onto the repeat', () => {
  const f = (n) => FUNCTIONS.get(n);
  assert.equal(argumentSlot(f('SUM'), 0), 0);
  assert.equal(argumentSlot(f('SUM'), 5), 1);
  assert.equal(argumentSlot(f('SUMIFS'), 3), 1);
  assert.equal(argumentSlot(f('SUMIFS'), 4), 2);
  assert.equal(argumentSlot(f('IFS'), 2), 0);
  assert.equal(argumentSlot(f('IFS'), 3), 1);
  assert.equal(argumentSlot(f('ROUND'), 9), 1);
  assert.equal(argumentSlot(f('TEXTJOIN'), 6), 2);
});
