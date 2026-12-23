# Audit Flowly

## Backend (2026-12-23)

Cakupan: semua kode di `backend/src`, migrasi, Dockerfile, Compose, dan contoh env, termasuk perubahan yang belum di-commit. Test dibaca sebagian. Temuan logika berasal dari membaca kode; belum bisa diuji saat berjalan karena backend tidak bisa dikompilasi.

### Status perbaikan (2026-12-23)

- **Selesai:** semua temuan kritis dan tinggi (1-11), serta 12-15, 17, 19, 20, 21, 22, 24, dan 25.
- **Sebagian:** 23. Sesi kedaluwarsa milik user dihapus saat user itu login; belum ada pembersihan berkala.
- **Selesai di tahap 4:** 16 (rate limit), 18 (penyajian frontend).
- **Terbuka:** 26 (`chrono`). `chrono` dan `chrono-tz` tidak lagi dipelihara, tetapi belum ada kerentanan yang diketahui (`cargo audit`, 2026-12-23).
- **Dependensi frontend:** `npm audit` melaporkan 5 peringatan dari `svgo`, alat yang dibawa Astro. Paket ini hanya berjalan saat build dan tidak ikut ke browser. Satu-satunya perbaikan otomatis menurunkan Astro ke versi 5, jadi tunggu perbaikan dari Astro.

Nomor baris di bawah mengacu pada kode sebelum perbaikan.

### Kritis

1. **Backend tidak bisa dikompilasi (40 error).**
   - 21 error: makro `sqlx::query!` butuh `DATABASE_URL` atau cache `.sqlx`. Keduanya tidak tersedia, dan `docker build` akan gagal karena hal yang sama.
   - 19 error kode di `services/auth.rs` dan `middleware/auth/csrf.rs`: `.await` di closure biasa, transaksi dikirim ke fungsi yang meminta `&PgPool`, `time` dicampur dengan `chrono`, `?` di fungsi yang tidak mengembalikan `Result`, `;` berlebih di akhir `refresh`, serta import dan generic yang kurang.
2. **Sesi tidak pernah valid setelah login atau register.** `services/auth.rs:142,198` membuang token mentah; `handlers/auth.rs:77,117` mengirim `token_hash` sebagai cookie. Saat dibaca, cookie di-hash lagi (`handlers/auth.rs:53`), jadi tidak pernah cocok. Selain itu, pembuatan token meng-hash byte mentah (`services/auth.rs:64`), sedangkan pembacaan meng-hash teks hex. Keduanya harus diperbaiki.
3. **`/auth/me` selalu 401.** `services/auth.rs:243` mencari user dengan `find_by_email`, tetapi yang diberikan adalah UUID user.
4. **Proteksi CSRF tidak terpasang.** Perubahan yang belum di-commit menghapusnya dari `routes/mod.rs`; `csrf_middleware` tidak dipanggil di mana pun. PRD mewajibkannya.

### Tinggi

5. **Register tidak atomik.** `repositories/workspaces.rs:31` membuka transaksi sendiri dari pool. Kalau error kompilasi diakali dengan mengirim `pool`, user yang belum di-commit tidak terlihat dan insert member gagal di foreign key. Repository perlu menerima koneksi transaksi.
6. **Tidak ada validasi input.** Password kosong diterima, format email tidak dicek, dan nama lebih dari 100 karakter menjadi error 500.
7. **Email tidak dinormalisasi.** `A@x.com` dan `a@x.com` menjadi dua akun. PRD meminta trim dan lowercase saat register dan login.
8. **Route `/api/v1/health` hilang.** Handler-nya ada, tetapi tidak didaftarkan. Healthcheck di `docker-compose.prod.yml` akan selalu gagal.
9. **`TRUSTED_ORIGINS` wajib, tetapi tidak ada** di `.env`, kedua contoh env, maupun Compose produksi. Aplikasi akan berhenti saat start.
10. **Logout bisa gagal diam-diam.** `services/auth.rs:338` mengabaikan error database, sehingga klien menerima 204 padahal sesi masih aktif.
11. **Dev-dependency terhapus.** `tests/health.rs` memakai `tower` dan `http-body-util` yang dihapus dari `Cargo.toml` di perubahan yang belum di-commit.

### Sedang

12. **Konfigurasi sesi diabaikan.** Nama cookie di-hardcode `token` (bukan `SESSION_COOKIE_NAME`), dan masa sesi di database di-hardcode 168 jam sementara cookie memakai `SESSION_TTL_HOURS`.
13. **`categories::deactivate` tidak memfilter `workspace_id`.** Belum dipanggil, tetapi begitu dipakai di endpoint, pengguna bisa menonaktifkan kategori workspace lain kecuali handler mengeceknya sendiri.
14. **Email terdaftar bisa ditebak dari waktu respons login.** Email tak dikenal langsung ditolak tanpa verifikasi Argon2 (`services/auth.rs:188`).
15. **Argon2 berjalan di thread async.** Hash yang berat menahan request lain; pakai `tokio::task::spawn_blocking`.
16. **Tidak ada rate limit login.** PRD tidak memintanya secara eksplisit, tetapi perlu diputuskan sebelum rilis.
17. **Respons register berisi workspace palsu** dengan `id: "placeholder"` (`handlers/auth.rs:88`).
18. **Frontend tidak disajikan.** Dockerfile menyalin `frontend/dist`, tetapi router tidak punya route file statis.
19. **Alur auth tidak punya test.** Yang ada hanya test skema, config, dan health.

### Rendah

20. Kategori bawaan berbeda dari saran PRD, dan workspace Business mendapat kategori pribadi seperti "Salary".
21. Komentar di `services/auth.rs:194` menyebut sesi lama dibatalkan, padahal hanya di-query. PRD membolehkan banyak sesi, jadi hapus query dan komentarnya.
22. `updated_at` tidak diperbarui saat kategori dinonaktifkan.
23. Sesi kedaluwarsa tidak dibersihkan berkala; `cleanup_expired` tidak pernah dipanggil.
24. Password salah dicatat sebagai `error`, sehingga log berisik.
25. Kode bisa dihapus: `find_categories` (duplikat `find_active`), dependency `rand`, dan `time` setelah pindah ke `chrono`.
26. `cargo audit`: tidak ada kerentanan. `chrono` dan `chrono-tz` ditandai tidak lagi dipelihara; pantau, tidak mendesak.

### Yang sudah baik

- Semua query memakai parameter; tidak ditemukan celah SQL injection.
- Skema mencegah transaksi memakai akun atau kategori dari workspace lain.
- Detail error internal tidak dikirim ke klien.
- Mode produksi mewajibkan cookie `Secure` dan origin `https://`.

## Database

Migrasi `0001` sudah dibaca bersama backend; tidak ada bug yang ditemukan.

## Frontend

Belum diaudit.
