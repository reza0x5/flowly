# Ikut mengembangkan Flowly

Laporan bug, ide, dan pull request diterima dalam bahasa Indonesia atau Inggris.

Untuk fitur baru, buka issue dulu sebelum menulis kode. Flowly sengaja dibuat kecil, dan [rencananya](docs/PLAN.md) menjelaskan apa yang tidak akan masuk versi 1.

Saat melaporkan bug, sertakan versi Flowly, langkah untuk mengulangnya, dan log dari `docker compose logs app`. Hapus dulu password dan data keuangan dari log atau screenshot. Celah keamanan dilaporkan lewat [SECURITY.md](SECURITY.md), bukan issue.

## Menjalankan di komputer sendiri

Siapkan Rust stable, Node.js 24, dan Docker.

```sh
cp .env.example .env
docker compose up -d db
```

Jalankan backend dan frontend di dua terminal:

```sh
cd backend && cargo run
```

```sh
cd frontend && npm install && npm run dev
```

Buka <http://localhost:4321>. Perubahan database berjalan otomatis saat backend menyala, dan semua pengaturan dijelaskan di `.env.example`.

## Sebelum mengirim pull request

Pemeriksaan ini juga berjalan di GitHub. Test backend membutuhkan database yang menyala, tapi memakai database sementara sehingga data Anda tidak tersentuh.

```sh
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

```sh
cd frontend
npm run check
npm test
npm run build
```

## Aturan yang perlu dijaga

- Uang disimpan sebagai rupiah bulat (`BIGINT` di database, `i64` di Rust).
- Saldo dan sisa hutang dihitung dari transaksi, tidak disimpan.
- Setiap query dibatasi oleh workspace milik pengguna. Data orang lain dijawab 404.
- Migrasi yang sudah dirilis tidak boleh diubah. Buat file baru di `backend/migrations/`.
- Halaman tidak boleh memuat aset dari server lain.
- Logika uang dan akses data harus punya test.

Kontribusi Anda dirilis dengan lisensi [AGPL-3.0](LICENSE).
