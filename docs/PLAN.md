# Rencana Flowly v1

Dokumen ini menggantikan `PRD.md` lama dan menjadi acuan tunggal. Kalau isinya bertentangan dengan dokumen lain, ikuti dokumen ini.

## Produk

Flowly adalah aplikasi web untuk mencatat uang pribadi dan uang usaha kecil di satu tempat, tanpa mencampur keduanya.

**Bentuk:** open source (AGPL-3.0) dan self-hosted. Setiap orang memasang Flowly di Docker atau server miliknya sendiri. Tidak ada layanan publik yang kami kelola.

**Pengguna:** orang yang ingin data keuangannya tetap di server sendiri, dimulai dari pemilik project ini. UI berbahasa Indonesia dulu.

**Pembeda:** ringan, berbahasa Indonesia, uang pribadi dan usaha terpisah, dan gampang dipasang. Flowly tidak mengejar banyaknya fitur.

Flowly harus bisa menjawab tiga pertanyaan:

1. Uang gw sekarang ada berapa, dan di mana saja?
2. Bulan ini masuk dan keluar berapa?
3. Paling banyak habis untuk apa?

**v1 selesai kalau** pengeluaran bisa dicatat dari HP dalam waktu kurang dari 10 detik, saldo selalu cocok dengan riwayat transaksi, data bisa dipulihkan dari backup, dan orang lain bisa memasangnya hanya dengan mengikuti README.

**Bukan bagian v1:** budget, transaksi berulang, invoice, stok, pajak, multi-mata uang, anggota tim, koneksi bank, dan aplikasi native.

## Aturan inti

- Uang disimpan sebagai rupiah bulat (`BIGINT`/`i64`), tidak pernah float.
- Saldo selalu dihitung: saldo awal + masuk - keluar + transfer masuk - transfer keluar. Tidak ada kolom saldo tersimpan.
- Transfer tidak dihitung sebagai pemasukan atau pengeluaran.
- Tanggal transaksi adalah tanggal kalender tanpa zona waktu. "Hari ini" mengikuti `APP_TIMEZONE`.
- Setiap query data workspace dibatasi oleh keanggotaan user. Data milik orang lain dijawab 404.
- Akun dan kategori diarsipkan, bukan dihapus. Akun arsip tetap masuk total saldo.
- Transaksi bertanggal masa depan ikut dihitung dalam saldo.
- Nominal maksimal Rp1 triliun per transaksi, supaya total tetap presisi di JavaScript.
- Bayar hutang adalah transaksi keluar yang ditautkan ke hutang, jadi sisa hutang selalu dihitung dari transaksi. Pembayaran mengisi cicilan secara berurutan; menghapus hutang tidak menghapus transaksinya.
- Total saldo tidak dikurangi sisa hutang; keduanya ditampilkan terpisah.
- Selisih masuk dan keluar disebut "arus kas", bukan "laba".

## Yang berubah dari PRD lama

| Topik | PRD lama | Sekarang |
| --- | --- | --- |
| Saldo minus | Transaksi ditolak | Diizinkan, dengan peringatan di UI |
| Dashboard dan laporan | 4 endpoint, 2 halaman | 1 endpoint ringkasan, 1 halaman |
| Alamat API | Sebagian tidak memuat workspace | Semua di bawah `/workspaces/{id}` |
| Arsip | Tidak bisa dipulihkan | Bisa dipulihkan |
| Registrasi | Selalu terbuka | Tertutup setelah pemilik mendaftar |
| Saldo awal | Tidak bisa diubah | Bisa dikoreksi |
| Bahasa UI | Tidak ditentukan | Indonesia, HP lebih dulu |

Saldo minus diizinkan karena Flowly mencatat kejadian, bukan memproses pembayaran. Menolak pengeluaran nyata hanya karena pemasukan belum dicatat membuat data tidak lengkap. Ini juga menghilangkan kebutuhan mengunci saldo saat ada transaksi bersamaan.

## Kategori bawaan

| Workspace | Pemasukan | Pengeluaran |
| --- | --- | --- |
| Pribadi | Gaji, Freelance, Dari Usaha, Bonus & THR, Hadiah, Investasi, Lainnya | Makan & Minum, Belanja Harian, Transportasi, Tempat Tinggal, Tagihan & Internet, Kesehatan, Pendidikan, Hiburan, Keluarga, Cicilan, Donasi & Zakat, Lainnya |
| Usaha | Penjualan, Jasa, Setoran Modal, Lainnya | Bahan & Stok, Operasional, Gaji & Upah, Pemasaran, Hosting & Software, Peralatan, Pengiriman, Pajak & Administrasi, Cicilan, Ambilan Pemilik, Lainnya |

Uang yang pindah dari usaha ke pribadi dicatat dua kali: "Ambilan Pemilik" di Usaha dan "Dari Usaha" di Pribadi. Arah sebaliknya dicatat sebagai pengeluaran pribadi dan "Setoran Modal".

## API

Semua di bawah `/api/v1`. Semua sudah jadi.

| Method | Path | Fungsi |
| --- | --- | --- |
| PATCH | `/workspaces/{wid}` | Ganti nama |
| GET, POST | `/workspaces/{wid}/accounts` | Daftar dengan saldo (termasuk arsip), buat |
| PATCH | `/workspaces/{wid}/accounts/{id}` | Ubah nama, jenis, saldo awal, atau status arsip |
| GET, POST | `/workspaces/{wid}/categories` | Daftar (termasuk arsip), buat |
| PATCH | `/workspaces/{wid}/categories/{id}` | Ubah nama atau status arsip |
| GET, POST | `/workspaces/{wid}/transactions` | Daftar dengan filter dan halaman, buat |
| PUT, DELETE | `/workspaces/{wid}/transactions/{id}` | Ganti seluruh isi, hapus |
| GET, POST | `/workspaces/{wid}/debts` | Daftar dengan sisa, jatuh tempo, dan tunggakan; buat |
| PUT, DELETE | `/workspaces/{wid}/debts/{id}` | Ganti seluruh isi, hapus |
| GET | `/workspaces/{wid}/transactions.csv` | Unduh semua transaksi |
| GET | `/workspaces/{wid}/summary?start=&end=` | Total saldo, masuk, keluar, arus kas, deret waktu, dan rincian kategori |

Daftar workspace sudah tersedia di `/auth/me`. `/auth/registration` memberi tahu apakah pendaftaran masih terbuka.

## Halaman

| Path | Isi |
| --- | --- |
| `/login`, `/register` | Masuk dan daftar |
| `/` | Saldo per akun, arus kas periode terpilih, grafik, rincian kategori, transaksi terbaru |
| `/transactions` | Daftar, filter, serta form tambah dan ubah |
| `/debts` | Hutang, cicilan bulanan, jatuh tempo, dan tombol bayar |
| `/settings` | Akun, kategori, nama workspace, unduh CSV, keluar |

Tombol "Catat" dan pemilih Pribadi/Usaha selalu terlihat. Astro statis dengan TypeScript biasa, tanpa framework UI. Grafik memakai HTML dan CSS biasa: pengeluaran per hari di mode Bulan, masuk dan keluar per bulan di mode Tahun. Semua aset, termasuk font, disajikan dari server sendiri; tidak ada permintaan ke pihak lain. Setiap halaman menangani keadaan memuat, kosong, dan gagal.

## Tahapan

### 0. Fondasi: selesai

Skema database, konfigurasi, auth, CSRF, health, dan image Docker.

### 1. API inti: selesai

Workspace, akun, kategori, dan transaksi.

Selesai kalau test membuktikan: saldo benar setelah tambah, ubah, dan hapus; transfer tidak mengubah total; user A tidak bisa membaca atau mengubah data user B; akun dan kategori dari workspace lain ditolak.

### 2. API ringkasan: selesai

Selesai kalau semua angka cocok dengan data uji yang dihitung manual, termasuk batas tanggal, transfer, dan akun arsip.

### 3. Frontend: selesai

Template bawaan Astro dibuang, lalu semua halaman di atas dibangun.

Selesai kalau alur daftar, buat akun, catat masuk, keluar, transfer, dan lihat dashboard berhasil di browser pada ukuran HP dan desktop, serta pindah workspace tidak menampilkan data lama.

### 3b. Hutang dan cicilan: selesai

Ditambahkan setelah uji pakai pertama. Belum termasuk piutang (uang yang dipinjam orang lain), pengingat, dan perhitungan bunga otomatis.

### 4. Paket self-host: selesai

Panduannya di [`INSTALL.md`](INSTALL.md).

- Axum menyajikan frontend; path API yang tidak dikenal tetap menjawab JSON 404.
- Opsi HTTP untuk jaringan rumah, diaktifkan secara eksplisit dan disertai peringatan. Bawaannya tetap HTTPS.
- Pendaftar pertama menjadi pemilik, lalu pendaftaran tertutup otomatis.
- Rate limit login per email, dan reset password lewat perintah di server.
- Export transaksi ke CSV.
- Script backup dan restore PostgreSQL.

Selesai kalau pemasangan dari nol dengan file Compose berhasil, dan restore backup benar-benar dicoba.

### 5. Rilis publik: siap dirilis

Mulai dari 0.1.0 sebagai masa uji coba; 1.0.0 menyusul setelah sekitar sebulan dipakai.

- Image Docker siap pakai untuk amd64 dan arm64, dengan nomor versi.
- README Indonesia dan Inggris: pasang, update, backup, dan HTTPS.
- `CHANGELOG.md`, panduan kontribusi, dan cara melaporkan celah keamanan.
- CI yang menjalankan test sebelum image diterbitkan.
- Pemilik memakai versi ini sekitar sebulan sebelum diumumkan.

Sejak rilis pertama, migrasi yang sudah terbit tidak boleh diedit; perubahan skema selalu lewat migrasi baru.

### Setelah v1

Prioritas ditentukan setelah aplikasi dipakai sungguhan sekitar sebulan. Kandidat awal: transaksi berulang, lalu budget.
