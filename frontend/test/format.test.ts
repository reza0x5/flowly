import assert from 'node:assert/strict';
import { test } from 'node:test';
import { effectOn, groupDigits, isoDate, parseAmount, periodRange } from '../src/lib/format.ts';

test('amounts are grouped and parsed back', () => {
  assert.equal(groupDigits('1500000'), '1.500.000');
  assert.equal(groupDigits('abc'), '');
  assert.equal(parseAmount('Rp 1.500.000'), 1500000);
});

test('periods cover whole months and years', () => {
  const today = new Date(2026, 0, 31, 23, 59);
  assert.equal(isoDate(today), '2026-01-31');
  assert.deepEqual(periodRange('month', 1, today), { start: '2026-02-01', end: '2026-02-28' });
  assert.deepEqual(periodRange('month', -1, today), { start: '2025-12-01', end: '2025-12-31' });
  assert.deepEqual(periodRange('year', -1, today), { start: '2025-01-01', end: '2025-12-31' });
});

test('a transaction affects only its own accounts', () => {
  const base = { amount: 10, account_id: 'a', from_account_id: null, to_account_id: null };
  assert.equal(effectOn('a', { ...base, type: 'income' }), 10);
  assert.equal(effectOn('a', { ...base, type: 'expense' }), -10);
  assert.equal(effectOn('b', { ...base, type: 'expense' }), 0);
  const move = { type: 'transfer', amount: 5, account_id: null, from_account_id: 'a', to_account_id: 'b' } as const;
  assert.deepEqual(['a', 'b', 'c'].map((id) => effectOn(id, move)), [-5, 5, 0]);
});
