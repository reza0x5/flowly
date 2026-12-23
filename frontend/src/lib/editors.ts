import {
  api,
  ApiError,
  type Account,
  type AccountType,
  type Category,
  type CategoryType,
  type Debt,
  type Transaction,
  type TransactionType,
  type Workspace,
} from './api';
import { refresh, renameWorkspace, type Context } from './app';
import { h, toast } from './dom';
import { amountField, choiceField, openForm, selectField, textField } from './form';
import { effectOn, isoDate, parseAmount, rupiah } from './format';

export const ACCOUNT_TYPES: Record<AccountType, string> = {
  cash: 'Tunai',
  bank: 'Bank',
  e_wallet: 'E-wallet',
};

const toOptions = (labels: Record<string, string>) =>
  Object.entries(labels).map(([value, label]) => ({ value, label }));

async function done(message: string) {
  toast(message);
  await refresh();
}

function archiveAction(path: string, item: { is_active: boolean }) {
  return {
    label: item.is_active ? 'Arsipkan' : 'Pulihkan',
    action: async () => {
      await api('PATCH', path, { is_active: !item.is_active });
      await done(item.is_active ? 'Diarsipkan' : 'Dipulihkan');
    },
  };
}

export function openAccount({ base }: Context, account?: Account) {
  const path = `${base}/accounts/${account?.id}`;
  openForm({
    title: account ? 'Ubah akun' : 'Akun baru',
    body: [
      textField('name', 'Nama akun', {
        value: account?.name ?? '',
        placeholder: 'BCA, GoPay, Dompet',
        maxlength: 100,
        required: true,
      }),
      choiceField('type', 'Jenis', toOptions(ACCOUNT_TYPES), account?.type ?? 'cash', 'segment'),
      amountField('opening_balance', 'Saldo awal (Rp)', account?.opening_balance ?? ''),
    ],
    submit: async (data) => {
      const body = {
        name: data.get('name'),
        type: data.get('type'),
        opening_balance: parseAmount(String(data.get('opening_balance'))),
      };
      await (account ? api('PATCH', path, body) : api('POST', `${base}/accounts`, body));
      await done('Akun tersimpan');
    },
    extra: account && archiveAction(path, account),
  });
}

export function openCategory({ base }: Context, type: CategoryType, category?: Category) {
  const path = `${base}/categories/${category?.id}`;
  const kind = type === 'income' ? 'pemasukan' : 'pengeluaran';
  openForm({
    title: category ? 'Ubah kategori' : `Kategori ${kind} baru`,
    body: [
      textField('name', 'Nama kategori', {
        value: category?.name ?? '',
        maxlength: 100,
        required: true,
      }),
    ],
    submit: async (data) => {
      const name = data.get('name');
      await (category
        ? api('PATCH', path, { name })
        : api('POST', `${base}/categories`, { name, type }));
      await done('Kategori tersimpan');
    },
    extra: category && archiveAction(path, category),
  });
}

export function openWorkspace({ base, workspace }: Context) {
  openForm({
    title: 'Ubah nama ruang',
    body: [textField('name', 'Nama', { value: workspace.name, maxlength: 100, required: true })],
    submit: async (data) => {
      renameWorkspace(await api<Workspace>('PATCH', base, { name: data.get('name') }));
      await done('Nama tersimpan');
    },
  });
}

export function openDebt({ base }: Context, debt?: Debt) {
  const path = `${base}/debts/${debt?.id}`;
  openForm({
    title: debt ? 'Ubah hutang' : 'Hutang baru',
    body: [
      textField('name', 'Nama hutang', {
        value: debt?.name ?? '',
        placeholder: 'Cicilan motor, pinjam ke Budi',
        maxlength: 100,
        required: true,
      }),
      amountField('total', 'Total yang harus dibayar (Rp)', debt?.total ?? '', {
        hint: debt
          ? 'Termasuk bunga dan yang sudah dibayar lewat Flowly.'
          : 'Termasuk bunga. Kalau hutangnya sudah berjalan, isi sisanya saja.',
      }),
      amountField('monthly_amount', 'Cicilan per bulan (Rp, opsional)', debt?.monthly_amount ?? '', {
        hint: 'Kosongkan kalau dibayar sekaligus atau tidak rutin.',
      }),
      textField(
        'first_due_date',
        'Jatuh tempo pertama',
        { type: 'date', value: debt?.first_due_date ?? '' },
        'Wajib untuk cicilan. Bulan berikutnya mengikuti tanggal ini.',
      ),
    ],
    submit: async (data) => {
      const body = {
        name: data.get('name'),
        total: parseAmount(String(data.get('total'))),
        monthly_amount: parseAmount(String(data.get('monthly_amount'))) || null,
        first_due_date: data.get('first_due_date') || null,
      };
      await (debt ? api('PUT', path, body) : api('POST', `${base}/debts`, body));
      await done('Hutang tersimpan');
    },
    extra: debt && {
      label: 'Hapus',
      confirm: 'Hapus? Riwayat bayar tetap ada',
      action: async () => {
        await api('DELETE', path);
        await done('Hutang dihapus');
      },
    },
  });
}

const TRANSACTION_TYPES: Record<TransactionType, string> = {
  expense: 'Keluar',
  income: 'Masuk',
  transfer: 'Transfer',
};

/** `paying` prefills a new expense with the next installment of a debt. */
export function openTransaction(context: Context, existing?: Transaction, paying?: Debt) {
  const { base, workspace, accounts, categories, debts } = context;
  if (!existing && !accounts.some((a) => a.is_active)) {
    openAccount(context);
    return;
  }

  const lastAccountKey = `flowly.account.${workspace.id}`;
  const used = [existing?.account_id, existing?.from_account_id, existing?.to_account_id];
  const accountOptions = accounts
    .filter((a) => a.is_active || used.includes(a.id))
    .map((a) => ({ value: a.id, label: `${a.name} · ${rupiah(a.balance)}` }));
  const remembered = localStorage.getItem(lastAccountKey);
  const firstAccount =
    existing?.account_id ??
    existing?.from_account_id ??
    accountOptions.find((o) => o.value === remembered)?.value ??
    accountOptions[0]?.value;

  const details = h('div', { class: 'stack' });
  const warning = h('p', { class: 'warning', role: 'status' });

  function renderDetails(type: TransactionType) {
    if (type === 'transfer') {
      const to =
        existing?.to_account_id ?? accountOptions.find((o) => o.value !== firstAccount)?.value;
      details.replaceChildren(
        selectField('from_account_id', 'Dari akun', accountOptions, firstAccount),
        selectField('to_account_id', 'Ke akun', accountOptions, to),
      );
      return;
    }
    const options = categories
      .filter((c) => c.type === type && (c.is_active || c.id === existing?.category_id))
      .map((c) => ({ value: c.id, label: c.name }));
    const category =
      existing?.category_id ??
      (paying && options.find((o) => o.label.toLowerCase() === 'cicilan')?.value);
    const debtId = existing?.debt_id ?? paying?.id;
    const debtOptions = debts
      .filter((d) => d.remaining > 0 || d.id === debtId)
      .map((d) => ({ value: d.id, label: `${d.name} · sisa ${rupiah(d.remaining)}` }));
    details.replaceChildren(
      choiceField('category_id', 'Kategori', options, category ?? undefined, 'chips'),
      selectField(
        'account_id',
        type === 'income' ? 'Masuk ke akun' : 'Dari akun',
        accountOptions,
        firstAccount,
      ),
      ...(type === 'expense' && debtOptions.length
        ? [
            selectField(
              'debt_id',
              'Untuk bayar hutang',
              [{ value: '', label: 'Bukan bayar hutang' }, ...debtOptions],
              debtId,
            ),
          ]
        : []),
    );
  }

  function read(data: FormData) {
    const id = (name: string) => (data.get(name) as string | null) || null;
    return {
      type: data.get('type') as TransactionType,
      amount: parseAmount(String(data.get('amount'))),
      account_id: id('account_id'),
      category_id: id('category_id'),
      debt_id: id('debt_id'),
      from_account_id: id('from_account_id'),
      to_account_id: id('to_account_id'),
      transaction_date: data.get('transaction_date'),
      description: data.get('description'),
    };
  }

  const type = existing?.type ?? 'expense';
  renderDetails(type);
  const form = openForm({
    title: existing ? 'Ubah transaksi' : paying ? `Bayar ${paying.name}` : 'Catat transaksi',
    body: [
      choiceField('type', 'Jenis', toOptions(TRANSACTION_TYPES), type, 'segment'),
      amountField('amount', 'Nominal (Rp)', existing?.amount ?? paying?.next_amount ?? '', { big: true }),
      warning,
      details,
      h(
        'div',
        { class: 'pair' },
        textField('transaction_date', 'Tanggal', {
          type: 'date',
          value: existing?.transaction_date ?? isoDate(new Date()),
          required: true,
        }),
        textField('description', 'Catatan (opsional)', {
          value: existing?.description ?? '',
          maxlength: 500,
        }),
      ),
    ],
    submit: async (data) => {
      const body = read(data);
      if (body.type !== 'transfer' && !body.category_id) {
        throw new ApiError('Pilih satu kategori.', 'category_id');
      }
      await (existing
        ? api('PUT', `${base}/transactions/${existing.id}`, body)
        : api('POST', `${base}/transactions`, body));
      const account = body.account_id ?? body.from_account_id;
      if (account) localStorage.setItem(lastAccountKey, account);
      await done('Transaksi tersimpan');
    },
    extra: existing && {
      label: 'Hapus',
      confirm: 'Yakin hapus?',
      action: async () => {
        await api('DELETE', `${base}/transactions/${existing.id}`);
        await done('Transaksi dihapus');
      },
    },
  });

  function updateWarning() {
    const next = read(new FormData(form));
    const account = accounts.find((a) => a.id === (next.account_id ?? next.from_account_id));
    let text = '';
    if (account) {
      const before = account.balance - (existing ? effectOn(account.id, existing) : 0);
      const after = before + effectOn(account.id, next);
      if (after < 0 && after < account.balance) {
        text = `Saldo ${account.name} akan minus: ${rupiah(after)}. Tetap bisa disimpan.`;
      }
    }
    warning.textContent = text;
  }
  form.addEventListener('change', (event) => {
    const target = event.target as HTMLInputElement;
    if (target.name === 'type') renderDetails(target.value as TransactionType);
    updateWarning();
  });
  form.addEventListener('input', updateWarning);
  form.querySelector<HTMLInputElement>('[name=amount]')!.focus();
}
