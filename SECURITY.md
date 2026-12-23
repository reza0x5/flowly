# Keamanan

*English: please report vulnerabilities privately through [GitHub's advisory form](https://github.com/reza0x5/flowly/security/advisories/new), not in a public issue. English reports are welcome.*

## Melaporkan celah

Laporkan lewat [formulir tertutup di GitHub](https://github.com/reza0x5/flowly/security/advisories/new), bukan issue publik. Sertakan versi Flowly, langkah untuk mengulangnya, dan dampaknya. Gunakan data contoh, bukan data keuangan asli.

Flowly dikelola sukarela, jadi waktu balasan tidak bisa dijanjikan. Perbaikan hanya dibuat untuk versi terbaru.

## Yang dilindungi Flowly

- Password disimpan sebagai hash Argon2id. Token sesi juga hanya disimpan dalam bentuk hash.
- Percobaan masuk dibatasi 10 kali per email setiap 15 menit.
- Permintaan yang mengubah data hanya diterima dari alamat di `FLOWLY_URL`.
- Setiap pengguna hanya bisa membuka datanya sendiri lewat aplikasi.

## Yang perlu Anda jaga

- Database dan backup tidak dienkripsi. Batasi akses ke server dan simpan backup di tempat aman.
- Gunakan HTTPS. Opsi HTTP hanya untuk jaringan rumah yang Anda percaya.
- Batas percobaan masuk dihitung per email, jadi orang yang tahu email Anda bisa menghalangi Anda masuk untuk sementara. Kalau Flowly terbuka ke internet, tambahkan lapisan seperti Cloudflare Access.
- Flowly belum mendukung verifikasi dua langkah.
