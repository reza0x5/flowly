# Flowly

[English](README.en.md)

Catat uang pribadi dan uang usaha di satu tempat, tanpa tercampur. Flowly berjalan di server Anda sendiri.

![Tampilan Flowly di HP: ringkasan, hutang, dan catat transaksi](docs/images/flowly.png)

Buka Flowly untuk melihat berapa uang Anda, di mana letaknya, dan paling banyak habis untuk apa bulan ini. Tampilannya dibuat untuk HP lebih dulu, karena pengeluaran paling gampang dicatat saat baru terjadi.

## Isinya

- Ruang Pribadi dan Usaha dengan akun, kategori, dan laporan masing-masing
- Pemasukan, pengeluaran, dan transfer antar akun, dengan saldo yang selalu dihitung dari riwayatnya
- Hutang dan cicilan bulanan, lengkap dengan sisa, jatuh tempo, dan tunggakan
- Ringkasan per bulan atau per tahun
- Unduhan CSV yang bisa dibuka di Excel
- Mode gelap

Flowly hanya mengenal rupiah dan tidak terhubung ke bank. Budget, transaksi berulang, dan piutang belum tersedia.

## Pasang

Anda butuh server Linux dengan Git, Docker, dan Docker Compose.

```sh
git clone https://github.com/reza0x5/flowly.git
cd flowly
cp .env.production.example .env
```

Isi `POSTGRES_PASSWORD` dan `FLOWLY_URL` di `.env`, lalu jalankan:

```sh
docker compose up -d --wait
```

Buka alamatnya dan segera buat akun. Pendaftar pertama menjadi pemilik, dan setelah itu pendaftaran ditutup.

[Panduan lengkap](docs/INSTALL.md) menjelaskan akses lewat Cloudflare Tunnel, Tailscale, domain sendiri, atau jaringan rumah. Cara update, backup, dan reset password juga ada di sana.

## Privasi

Data Anda tersimpan di server Anda. Flowly tidak memakai analitik, dan halamannya tidak memuat apa pun dari server lain.

Isi database tidak dienkripsi, jadi orang yang menguasai server bisa membacanya. Simpan file backup dengan hati-hati.

## Ikut mengembangkan

Flowly ditulis dengan Rust, Astro, dan PostgreSQL. Mulai dari [CONTRIBUTING.md](CONTRIBUTING.md). Arah dan batasan project ada di [docs/PLAN.md](docs/PLAN.md), sedangkan perubahan tiap versi ada di [CHANGELOG.md](CHANGELOG.md).

Menemukan celah keamanan? Laporkan secara tertutup lewat [SECURITY.md](SECURITY.md).

## Lisensi

[AGPL-3.0](LICENSE). Anda bebas memakai dan mengubah Flowly. Kalau versi yang Anda ubah dipakai orang lain lewat jaringan, sediakan juga kode sumbernya untuk mereka.
