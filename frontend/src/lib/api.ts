export type AccountType = 'cash' | 'bank' | 'e_wallet';
export type CategoryType = 'income' | 'expense';
export type TransactionType = CategoryType | 'transfer';

export interface Workspace {
  id: string;
  name: string;
  type: 'personal' | 'business';
}
export interface Me {
  user: { id: string; name: string; email: string };
  workspaces: Workspace[];
}
export interface Registration {
  open: boolean;
  setup: boolean;
}
export interface Account {
  id: string;
  name: string;
  type: AccountType;
  opening_balance: number;
  balance: number;
  is_active: boolean;
}
export interface Category {
  id: string;
  name: string;
  type: CategoryType;
  is_active: boolean;
}
export interface Transaction {
  id: string;
  type: TransactionType;
  account_id: string | null;
  category_id: string | null;
  debt_id: string | null;
  from_account_id: string | null;
  to_account_id: string | null;
  amount: number;
  description: string | null;
  transaction_date: string;
}
export interface Debt {
  id: string;
  name: string;
  total: number;
  monthly_amount: number | null;
  first_due_date: string | null;
  paid: number;
  remaining: number;
  installments: number;
  installments_paid: number;
  next_amount: number | null;
  next_due_date: string | null;
  overdue_installments: number;
}
export interface TransactionPage {
  items: Transaction[];
  has_more: boolean;
}
export interface Bucket {
  date: string;
  income: number;
  expense: number;
}
export interface CategoryTotal {
  category_id: string;
  name: string;
  total: number;
}
export interface Summary {
  total_balance: number;
  total_income: number;
  total_expense: number;
  net_cash_flow: number;
  group_by: 'day' | 'month';
  series: Bucket[];
  income_by_category: CategoryTotal[];
  expense_by_category: CategoryTotal[];
}

export class ApiError extends Error {
  field?: string;

  constructor(message: string, field?: string) {
    super(message);
    this.field = field;
  }
}

const FIELD_MESSAGES: Record<string, string> = {
  name: 'Isi nama, maksimal 100 karakter.',
  email: 'Format email belum benar. Contoh: nama@email.com',
  password: 'Password harus 8 sampai 128 karakter.',
  amount: 'Isi nominal antara Rp1 dan Rp1 triliun.',
  opening_balance: 'Saldo awal harus antara Rp0 dan Rp1 triliun.',
  description: 'Catatan maksimal 500 karakter.',
  transaction_date: 'Tanggal harus antara tahun 1900 dan 2200.',
  account_id: 'Pilih akun yang masih aktif.',
  category_id: 'Pilih kategori yang masih aktif.',
  from_account_id: 'Pilih akun asal yang masih aktif.',
  to_account_id: 'Pilih akun tujuan yang aktif dan berbeda dari akun asal.',
  debt_id: 'Hutang ini tidak ditemukan. Mungkin sudah dihapus.',
  total: 'Isi total antara Rp1 dan Rp1 triliun.',
  monthly_amount: 'Cicilan tidak boleh melebihi total, dan paling lama 1.200 bulan.',
  first_due_date: 'Isi tanggal jatuh tempo pertama, antara tahun 1900 dan 2200.',
  end: 'Tanggal akhir tidak boleh sebelum tanggal awal.',
};

function toError(status: number, path: string, code?: string, field?: string): ApiError {
  if (field && FIELD_MESSAGES[field]) return new ApiError(FIELD_MESSAGES[field], field);
  if (status === 401) return new ApiError('Email atau password salah.');
  if (status === 429) return new ApiError('Terlalu banyak percobaan masuk. Coba lagi 15 menit lagi.');
  if (code === 'FORBIDDEN') return new ApiError('Pendaftaran di server ini sudah ditutup.');
  if (status === 403) {
    return new ApiError('Alamat ini belum diizinkan server. Samakan FLOWLY_URL di file .env server dengan alamat di browser.');
  }
  if (status === 404) return new ApiError('Data tidak ditemukan. Mungkin sudah dihapus.');
  if (status === 409) {
    return path.startsWith('/auth')
      ? new ApiError('Email ini sudah terdaftar. Coba masuk.', 'email')
      : new ApiError('Nama kategori ini sudah dipakai.', 'name');
  }
  if (status < 500) return new ApiError('Data yang dikirim belum lengkap atau tidak sesuai.');
  return new ApiError('Server sedang bermasalah. Coba lagi sebentar lagi.');
}

export async function api<T = void>(method: string, path: string, body?: unknown): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api/v1${path}`, {
      method,
      headers: body === undefined ? {} : { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError('Server tidak bisa dihubungi. Periksa koneksi, lalu coba lagi.');
  }
  if (response.status === 401 && path !== '/auth/login') {
    location.replace('/login');
    // The page is leaving, so callers must not render an error first.
    return new Promise(() => {});
  }
  if (response.status === 204) return undefined as T;
  const payload = await response.json().catch(() => null);
  if (!response.ok || !payload) {
    const error = payload?.error;
    throw toError(response.ok ? 500 : response.status, path, error?.code, error?.details?.field);
  }
  return payload.data;
}
