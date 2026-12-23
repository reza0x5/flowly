import type { Bucket, CategoryTotal, Debt, Transaction } from './api';
import type { Context } from './app';
import { h } from './dom';
import { openTransaction } from './editors';
import { compact, formatDate, rupiah } from './format';

export function transactionRow(context: Context, t: Transaction, withDate = false) {
  const account = (id: string | null) => context.accounts.find((a) => a.id === id)?.name ?? '?';
  const transfer = t.type === 'transfer';
  const title = transfer
    ? 'Transfer'
    : (context.categories.find((c) => c.id === t.category_id)?.name ?? '?');
  const place = transfer
    ? `${account(t.from_account_id)} ke ${account(t.to_account_id)}`
    : account(t.account_id);
  const date = withDate && formatDate(t.transaction_date, { day: 'numeric', month: 'short' });
  const debt = context.debts.find((d) => d.id === t.debt_id)?.name;
  const sign = { income: '+', expense: '−', transfer: '' }[t.type];
  return h(
    'li',
    {},
    h(
      'button',
      { type: 'button', class: 'row', onclick: () => openTransaction(context, t) },
      h(
        'span',
        { class: 'row-main' },
        h('span', { class: 'row-title' }, t.description || title),
        h(
          'span',
          { class: 'row-sub' },
          [date, t.description && title, debt, place].filter(Boolean).join(' · '),
        ),
      ),
      h('span', { class: `num ${t.type}` }, `${sign}${rupiah(t.amount)}`),
    ),
  );
}

/** "Jatuh tempo 5 Jan 2027", or how many installments were missed. */
export function dueStatus(debt: Debt) {
  if (!debt.next_due_date) return null;
  const date = formatDate(debt.next_due_date, { day: 'numeric', month: 'short', year: 'numeric' });
  if (!debt.overdue_installments) return h('span', { class: 'row-sub' }, `Jatuh tempo ${date}`);
  const missed = debt.monthly_amount ? `Telat ${debt.overdue_installments} cicilan` : 'Telat';
  return h('span', { class: 'row-sub late' }, `${missed}, sejak ${date}`);
}

export const byDueDate = (a: Debt, b: Debt) =>
  (a.next_due_date ?? '9999').localeCompare(b.next_due_date ?? '9999');

export function categoryBars(items: CategoryTotal[], tone: string, link: (id: string) => string) {
  const largest = items[0]?.total ?? 1;
  const sum = items.reduce((total, item) => total + item.total, 0);
  return h(
    'ul',
    { class: 'bars' },
    ...items.map((item) => {
      const fill = h('span', { class: `bar-fill ${tone}` });
      fill.style.inlineSize = `${(item.total / largest) * 100}%`;
      const share = Math.round((item.total / sum) * 100);
      return h(
        'li',
        {},
        h(
          'a',
          { href: link(item.category_id) },
          h('span', { class: 'bar-label' }, item.name),
          h('span', { class: 'num' }, rupiah(item.total)),
          h('span', { class: 'bar-track', 'aria-hidden': 'true' }, fill),
          h('span', { class: 'bar-share num' }, share < 1 ? '<1%' : `${share}%`),
        ),
      );
    }),
  );
}

/**
 * Months show income above and expense below one zero line, on one scale.
 * Days show expense only: a single payday would flatten every other bar.
 */
export function cashFlowChart(series: Bucket[], groupBy: 'day' | 'month') {
  const daily = groupBy === 'day';
  const highestIncome = Math.max(...series.map((b) => b.income));
  const highestExpense = Math.max(...series.map((b) => b.expense));
  const up = daily ? highestExpense : highestIncome;
  const down = daily ? 0 : highestExpense;
  const long = (b: Bucket) =>
    formatDate(
      b.date,
      groupBy === 'day' ? { day: 'numeric', month: 'long' } : { month: 'long', year: 'numeric' },
    );
  const tick = (b: Bucket, index: number) => {
    if (groupBy === 'month') return formatDate(b.date, { month: 'narrow' });
    return index === 0 || (index + 1) % 5 === 0 ? formatDate(b.date, { day: 'numeric' }) : '';
  };
  const hint = 'Arahkan atau ketuk grafik untuk melihat rincian.';
  const readout = h('p', { class: 'chart-readout num', 'aria-hidden': 'true' }, hint);
  const describe = (b: Bucket) =>
    `${long(b)}: masuk ${rupiah(b.income)}, keluar ${rupiah(b.expense)}`;

  const columns = series.map((bucket, index) => {
    const bar = (tone: 'income' | 'expense', highest: number) => {
      const element = h('span', { class: `col-bar ${tone}` });
      element.style.blockSize = highest ? `${(bucket[tone] / highest) * 100}%` : '0';
      return element;
    };
    const column = h(
      'div',
      { class: 'col', 'data-index': index },
      h('div', { class: 'col-half up' }, bar(daily ? 'expense' : 'income', up)),
      !daily && h('div', { class: 'col-half down' }, bar('expense', down)),
      h('span', { class: 'col-tick' }, tick(bucket, index)),
    );
    return column;
  });
  const plot = h('div', { class: 'plot', 'aria-hidden': 'true' }, ...columns);
  plot.style.setProperty('--rows', daily ? 'minmax(0, 1fr)' : `minmax(0, ${up || 1}fr) minmax(0, ${down || 1}fr)`);
  const select = (event: Event) => {
    const column = (event.target as Element).closest<HTMLElement>('.col');
    if (!column) return;
    for (const c of columns) c.classList.toggle('is-active', c === column);
    readout.textContent = describe(series[Number(column.dataset.index)]);
  };
  plot.addEventListener('pointerover', select);
  plot.addEventListener('pointerdown', select);
  plot.addEventListener('pointerleave', (event) => {
    if (event.pointerType !== 'mouse') return;
    for (const c of columns) c.classList.remove('is-active');
    readout.textContent = hint;
  });

  const rows = series.filter((b) => b.income || b.expense);
  return h(
    'div',
    { class: 'chart' },
    h(
      'div',
      { class: 'legend' },
      !daily && h('span', { class: 'key income' }, `Masuk, tertinggi ${compact(highestIncome)}`),
      h(
        'span',
        { class: 'key expense' },
        `${daily ? 'Keluar per hari' : 'Keluar'}, tertinggi ${compact(highestExpense)}`,
      ),
    ),
    plot,
    readout,
    h(
      'details',
      {},
      h('summary', {}, 'Lihat sebagai tabel'),
      h(
        'table',
        {},
        h(
          'thead',
          {},
          h(
            'tr',
            {},
            h('th', { scope: 'col' }, groupBy === 'day' ? 'Tanggal' : 'Bulan'),
            h('th', { scope: 'col', class: 'num' }, 'Masuk'),
            h('th', { scope: 'col', class: 'num' }, 'Keluar'),
          ),
        ),
        h(
          'tbody',
          {},
          ...rows.map((b) =>
            h(
              'tr',
              {},
              h('th', { scope: 'row' }, long(b)),
              h('td', { class: 'num' }, rupiah(b.income)),
              h('td', { class: 'num' }, rupiah(b.expense)),
            ),
          ),
        ),
      ),
    ),
  );
}
