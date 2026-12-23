# Memasang Flowly

Flowly berjalan sebagai dua container Docker: aplikasi dan PostgreSQL. Data tetap di server Anda. Isinya tidak dienkripsi di database, jadi siapa pun yang menguasai server bisa membacanya.

## Yang dibutuhkan

- Server Linux dengan Docker dan plugin Docker Compose
- Git
- RAM sekitar 2 GB saat memasang, karena image dibangun di server. Image siap pakai menyusul di rilis pertama.

## Pasang

1. Ambil kodenya dan siapkan pengaturan:

   ```sh
   git clone https://github.com/reza0x5/flowly.git
   cd flowly
   cp .env.production.example .env
   chmod 600 .env
   openssl rand -hex 24
   ```

2. Buka `.env`. Isi `POSTGRES_PASSWORD` dengan hasil perintah terakhir, lalu isi alamat sesuai [cara akses](#pilih-cara-akses) yang dipilih.

3. Jalankan. Build pertama bisa memakan beberapa menit.

   ```sh
   docker compose up -d --build --wait
   ```

4. Buka alamat Flowly di browser dan **langsung buat akun**. Pendaftar pertama menjadi pemilik, lalu pendaftaran tertutup.

## Pilih cara akses

### HTTPS lewat Tailscale (disarankan)

Hanya perangkat di tailnet Anda yang bisa membuka Flowly, dan tidak ada port yang dibuka ke internet. Pasang Tailscale di server dan HP, aktifkan HTTPS di admin console Tailscale, lalu jalankan di server:

```sh
sudo tailscale serve --bg 8080
```

Perintah itu menampilkan alamat Flowly. Isi di `.env` tanpa garis miring di akhir:

```env
FLOWLY_URL=https://nama-server.nama-tailnet.ts.net
```

### HTTPS lewat domain sendiri

Arahkan domain ke server, lalu pakai reverse proxy yang mengurus sertifikat. Contoh `Caddyfile` untuk Caddy yang berjalan langsung di server:

```caddy
flowly.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

```env
FLOWLY_URL=https://flowly.example.com
```

### HTTP di jaringan rumah

Paling mudah, tapi password dan data keuangan bisa dibaca orang lain di jaringan yang sama. Jangan dipakai kalau port-nya bisa dijangkau dari internet.

```env
FLOWLY_URL=http://192.168.1.10:8080
ALLOW_INSECURE_HTTP=true
PUBLISH_ADDRESS=0.0.0.0
```

Setelah mengubah `.env`, terapkan dengan `docker compose up -d --wait`.

## Backup

```sh
scripts/backup.sh
```

Hasilnya masuk ke folder `backups/`. **Salin juga ke perangkat lain**, karena backup di disk yang sama ikut hilang kalau disknya rusak. File backup berisi semua data keuangan, jadi simpan di tempat aman.

Untuk backup otomatis tiap pukul 02.00 dan menghapus yang lebih tua dari 30 hari, tambahkan lewat `crontab -e`:

```cron
0 2 * * * cd /path/ke/flowly && scripts/backup.sh && find backups -name '*.dump' -mtime +30 -delete
```

Tombol **Unduh CSV** di Setelan berguna untuk membuka transaksi di Excel, tapi bukan pengganti backup.

## Pulihkan backup

```sh
scripts/restore.sh backups/flowly-20270101-020000.dump
```

Script ini membuat backup dari data yang sekarang, lalu mengganti semuanya. Kalau file backup-nya rusak, data yang sekarang tidak disentuh.

Untuk pindah server, pasang Flowly di server baru, salin file backup-nya, lalu jalankan perintah yang sama.

## Update

```sh
scripts/backup.sh
git pull
docker compose up -d --build --wait
```

Perubahan database berjalan otomatis saat aplikasi menyala. Untuk kembali ke versi lama, pulihkan juga backup yang dibuat sebelum update.

## Masalah umum

Mulai dari log: `docker compose logs app`.

| Gejala | Solusi |
| --- | --- |
| `production requires https:// origins` di log | `FLOWLY_URL` memakai `http://`. Pakai HTTPS, atau isi `ALLOW_INSECURE_HTTP=true` untuk jaringan rumah. |
| "Alamat ini belum diizinkan server" | `FLOWLY_URL` harus sama persis dengan alamat di browser, termasuk port. Pesan ini menyebutnya `TRUSTED_ORIGINS`. |
| Selalu kembali ke halaman masuk | Flowly dibuka lewat HTTP padahal diatur untuk HTTPS. Buka lewat alamat HTTPS-nya. |
| Tidak bisa dibuka dari HP | Isi `PUBLISH_ADDRESS=0.0.0.0` untuk akses jaringan rumah, dan periksa firewall. |
| `password authentication failed` di log | `POSTGRES_PASSWORD` berubah setelah pemasangan pertama. Kembalikan ke nilai awal. |
| "Terlalu banyak percobaan masuk" | Tunggu 15 menit, atau jalankan `docker compose restart app`. |

**Lupa password:** jalankan perintah ini di server, lalu ketik password baru. Semua perangkat akan dikeluarkan.

```sh
docker compose exec app /app/flowly reset-password nama@email.com
```

**Menambah pengguna:** isi `ALLOW_REGISTRATION=true`, terapkan, minta orangnya mendaftar, lalu kembalikan ke `false`. Setiap pengguna punya data sendiri yang tidak terlihat pengguna lain di aplikasi.

**Berhenti:** `docker compose down` menghentikan Flowly dan menyimpan datanya. **Jangan tambahkan `-v`**, karena itu menghapus seluruh database.
