import type { Transaction } from './api';

const rupiahFormat = new Intl.NumberFormat('id-ID', {
  style: 'currency',
  currency: 'IDR',
  maximumFractionDigits: 0,
});
const numberFormat = new Intl.NumberFormat('id-ID');
const compactFormat = new Intl.NumberFormat('id-ID', {
  notation: 'compact',
  maximumFractionDigits: 1,
});

export const rupiah = (value: number) => rupiahFormat.format(value);
export const compact = (value: number) => compactFormat.format(value);

/** Digits only: "1.500.000" and "Rp 1500000" both become 1500000. */
export const parseAmount = (text: string) => Number(text.replace(/\D/g, ''));

export function groupDigits(text: string): string {
  const digits = text.replace(/\D/g, '').slice(0, 13);
  return digits ? numberFormat.format(Number(digits)) : '';
}

/** Local calendar date as YYYY-MM-DD, never shifted through UTC. */
export function isoDate(date: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

export function formatDate(iso: string, options: Intl.DateTimeFormatOptions): string {
  return new Intl.DateTimeFormat('id-ID', { ...options, timeZone: 'UTC' }).format(
    new Date(`${iso}T00:00:00Z`),
  );
}

export type Unit = 'month' | 'year';

/** The month or year `offset` steps away from the one containing `today`. */
export function periodRange(unit: Unit, offset: number, today: Date) {
  const year = today.getFullYear();
  const month = today.getMonth();
  const [start, end] =
    unit === 'month'
      ? [new Date(year, month + offset, 1), new Date(year, month + offset + 1, 0)]
      : [new Date(year + offset, 0, 1), new Date(year + offset, 11, 31)];
  return { start: isoDate(start), end: isoDate(end) };
}

type Movement = Pick<
  Transaction,
  'type' | 'amount' | 'account_id' | 'from_account_id' | 'to_account_id'
>;

/** How much a transaction changes the balance of one account. */
export function effectOn(accountId: string, t: Movement): number {
  if (t.type === 'transfer') {
    if (t.to_account_id === accountId) return t.amount;
    return t.from_account_id === accountId ? -t.amount : 0;
  }
  if (t.account_id !== accountId) return 0;
  return t.type === 'income' ? t.amount : -t.amount;
}
