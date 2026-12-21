# Kerso Tandhok

Platform pesan online mobile-first (PWA) dan dashboard admin untuk 1 cabang warung soto, dibangun dengan monorepo **Laravel for Rust (`apps/backend`)** + **Next.js (`apps/frontend`)** + **PostgreSQL 16**.

> **Catatan penting sebelum mulai (Windows Dev):**
> - Buka frontend melalui **`http://127.0.0.1:3000`** (bukan `localhost:3000`) agar cookie sesi `SameSite=Lax` otomatis terkirim ke backend `http://127.0.0.1:8000`.
> - Jika mesin memiliki Laravel Herd (`laravel.bat`), pastikan `%USERPROFILE%\.laravel\bin` berada di depan `PATH` sebelum menjalankan perintah `laravel`.
> - Container PostgreSQL memakai project terisolasi `name: kerso-tandhok` pada port `5432`.

## Prasyarat

| Komponen | Versi Minimum / Terverifikasi | Catatan |
| :--- | :--- | :--- |
| Docker Desktop | Engine `29+` | Menjalankan `postgres:16-alpine` (`kerso-tandhok-postgres`) |
| Rust (`rustup`, `rustc`, `cargo`) | `>= 1.99` (teruji `1.100.1`) | Windows: wajib Visual Studio 2022 Build Tools (`VCTools`) |
| Laravel CLI (Rust-aware) | `0.5.5` | Terpasang di `%USERPROFILE%\.laravel\bin\laravel.exe` |
| Node.js & npm | `^22.18.0 \|\| ^24.11.0 \|\| >=26.0.0` (teruji `v24.22.3`) | Untuk frontend Next.js (`apps/frontend`) |

## Struktur monorepo

```text
kerso-tandhok/
├── apps/
│   ├── backend/     # REST API, Durable Workflows, Queue, & Reverb WebSocket (Laravel for Rust 0.4)
│   ├── frontend/    # Web/PWA pelanggan & dashboard admin (Next.js 16 + TypeScript)
│   └── mobile/      # Rencana Fase 2 (belum diinisialisasi)
├── brand/           # Aset logo SVG tervalidasi (mark.svg, wordmark.svg, favicon.svg)
├── docs/            # PRD, roadmap, skema DB, workflow backend, & handover agen
├── AGENTS.md        # Acuan tunggal aturan produk & guardrails
└── DESIGN.md        # Baseline desain visual referensi
```

## Menjalankan proyek secara lokal (PowerShell)

### 1. Siapkan file environment (sekali saja)

Pastikan `apps/backend/.env` dan `apps/frontend/.env.local` sudah tersedia:

```powershell
# Backend (lewati jika apps\backend\.env sudah ada)
Copy-Item apps\backend\.env.example apps\backend\.env

# Frontend (lewati jika apps\frontend\.env.local sudah ada)
Copy-Item apps\frontend\.env.example apps\frontend\.env.local
```

Untuk dev lokal, pastikan nilai kunci Reverb lokal pada `apps/frontend/.env.local` cocok dengan `REVERB_APP_KEY` di `apps/backend/.env` (opsional, karena frontend juga membaca konfigurasi Reverb otomatis dari respons sesi admin):

```ini
NEXT_PUBLIC_API_URL=http://127.0.0.1:8000
NEXT_PUBLIC_REVERB_HOST=127.0.0.1
NEXT_PUBLIC_REVERB_PORT=8080
NEXT_PUBLIC_REVERB_SCHEME=http
NEXT_PUBLIC_REVERB_APP_KEY=kerso-tandhok-local-key
```

### 2. Nyalakan PostgreSQL, migrasi, seed, dan build backend

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend
$env:Path = "$env:USERPROFILE\.laravel\bin;$env:USERPROFILE\.cargo\bin;$env:Path"

# Nyalakan container PostgreSQL 16 (kerso-tandhok-postgres)
docker compose up -d --wait

# Jalankan seluruh migrasi & seeder pengaturan default (idempoten)
laravel migrate
laravel db:seed

# Build binary backend sekali agar tidak terjadi file-lock saat beberapa proses jalan bersamaan
cargo build --bin backend
```

### 3. Buat akun admin lokal (sekali saja)

Seeder tidak menanam password admin dummy. Buat akun admin sungguhan melalui perintah CLI `admin:create`:

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend
.\target\debug\backend.exe admin:create --name "Admin Warung" --email "admin@kersotandhok.local" --password "<password-min-8-karakter>"
```

*(Jalankan tanpa flag jika ingin mengisi nama, email, dan password secara interaktif.)*

### 4. Jalankan layanan backend (3 terminal terpisah)

**Terminal 1 — HTTP API (`http://127.0.0.1:8000`):**

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend
.\target\debug\backend.exe
```

**Terminal 2 — Reverb WebSocket Admin (`ws://127.0.0.1:8080`):**

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend
.\target\debug\backend.exe reverb:start --host=0.0.0.0 --port=8080
```

**Terminal 3 — Queue Worker (broadcast Reverb & Durable Workflows):**

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend
.\target\debug\backend.exe queue:work
```

### 5. Jalankan frontend Next.js (`http://127.0.0.1:3000`)

**Terminal 4 — Frontend PWA & Admin:**

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\frontend
npm install
npm run dev
```

## URL utama lokal

| Layanan / Halaman | URL | Keterangan |
| :--- | :--- | :--- |
| Halaman Pelanggan (Landing & Katalog) | `http://127.0.0.1:3000` | Guest bisa langsung pesan tanpa login |
| Checkout Guest / Member | `http://127.0.0.1:3000/checkout` | Pickup & Delivery (`Rp4.000/km` tanpa `ceil`) |
| Lacak Tiket Pesanan | `http://127.0.0.1:3000/pesanan` | Daftar tiket aktif & link unik per pesanan |
| Promo & Login Member | `http://127.0.0.1:3000/promo` | OTP WhatsApp (log lokal) & Google OAuth |
| Dashboard Admin | `http://127.0.0.1:3000/admin` | Login akun admin, kelola status order, buka/tutup, & CRUD menu |
| Health Check Backend | `http://127.0.0.1:8000/up` | Harus merespons `200 OK` |
| Health Check Reverb | `http://127.0.0.1:8080/up` | Harus merespons `200 OK` |

> **Catatan katalog awal kosong:** Seeder tidak mengarang harga atau menu fiktif. Setelah login di `http://127.0.0.1:3000/admin`, atur informasi warung (koordinat GPS, jam buka, nomor WA) dan tambahkan menu asli agar katalog di halaman utama terisi.

## Konfigurasi environment utama

### Backend (`apps/backend/.env`)

| Variabel | Wajib Lokal | Nilai Dev Lokal | Fungsi |
| :--- | :--- | :--- | :--- |
| `APP_KEY` | Ya | Dihasilkan Laravel | Enkripsi cookie sesi & HMAC OTP |
| `DATABASE_URL` | Ya | `postgres://postgres:postgres@127.0.0.1:5432/kerso_tandhok` | Koneksi PostgreSQL 16 |
| `FRONTEND_URL` | Ya | `http://127.0.0.1:3000` | Tujuan redirect callback Google OAuth |
| `CORS_ALLOWED_ORIGINS` | Ya | `http://127.0.0.1:3000,http://localhost:3000,...` | Origin frontend yang diizinkan mengirim cookie sesi |
| `REVERB_APP_ID`, `REVERB_APP_KEY`, `REVERB_APP_SECRET` | Ya | Nilai dev lokal di `.env` | Kredensial WebSocket khusus Admin (`private-admin.orders`) |
| `FILESYSTEM_DISK` | Ya | `local` | `local` saat dev; ubah ke `s3` + `AWS_*` untuk Cloudflare R2 produksi |
| `PAYMENT_GATEWAY`, `PAYMENT_WEBHOOK_SECRET` | Tidak (`[TBD]`) | Kosong | Aktivasi pembayaran online (pilihan final: Midtrans Sandbox `[REQ-004]`) |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | Tidak (`[TBD]`) | Kosong | Aktivasi login member Google 1-tap |
| `N8N_ADMIN_WEBHOOK_URL`, `FCM_SERVER_KEY` | Tidak (`[TBD]`) | Kosong | Opsional otomasi admin & push notifikasi pelanggan |

## Pengujian & verifikasi

### Backend (`apps/backend`)

Hentikan dulu proses `backend.exe` yang sedang berjalan sebelum menjalankan build/test di Windows agar binary tidak terkunci. Pastikan container PostgreSQL tetap menyala:

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend
$env:Path = "$env:USERPROFILE\.laravel\bin;$env:USERPROFILE\.cargo\bin;$env:Path"

cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo test
```

### Frontend (`apps/frontend`)

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\frontend

npm run lint
npm run typecheck
npm test
npm run build
```

## Mematikan semua layanan

1. Tekan `Ctrl+C` pada seluruh terminal yang menjalankan backend (`:8000`), Reverb (`:8080`), Queue Worker, dan frontend (`:3000`).
2. Matikan container PostgreSQL tanpa menghapus data:

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend
docker compose stop
```

## Pemecahan masalah umum

| Masalah | Penyebab | Solusi |
| :--- | :--- | :--- |
| `laravel --version` menampilkan Laravel Installer PHP (`5.x`) | PATH Laravel Herd mendahului Laravel CLI Rust | Jalankan `$env:Path = "$env:USERPROFILE\.laravel\bin;$env:USERPROFILE\.cargo\bin;$env:Path"` |
| Login admin berhasil tapi halaman langsung kembali `401` | Akses lewat `http://localhost:3000` sementara API di `http://127.0.0.1:8000` | Samakan host dengan membuka `http://127.0.0.1:3000/admin` |
| `cargo build` / `laravel migrate` gagal menulis `backend.exe` | Proses `backend.exe` masih berjalan di terminal lain | Hentikan dulu server, Reverb, dan queue worker (`Ctrl+C`), lalu jalankan ulang |
| OTP WhatsApp tidak masuk ke HP saat dev lokal | Gateway WhatsApp produksi belum dikonfigurasi (`[TBD]`) | Baca kode OTP 6 digit dari log stderr terminal server backend (`APP_ENV=local`) |
| Pembayaran online menampilkan status belum tersedia | Adapter Midtrans Sandbox (`[REQ-004]`) belum diaktifkan (`gateway_configured: false`) | Gunakan metode **Pickup + Bayar di Tempat** untuk uji transaksi lokal end-to-end |

## Dokumentasi lanjutan

- [Indeks Dokumentasi](./docs/README.md)
- [Product Requirements Document (PRD)](./docs/prd.md)
- [Skema Database PostgreSQL](./docs/schema.md)
- [Arsitektur & Workflow Backend](./docs/backend-workflow.md)
- [Roadmap Pengembangan](./docs/roadmap.md)
- [Handover & Kontrak API Lengkap](./docs/handover.md)
- [Panduan Deploy Produksi (Vercel + STB Debian ARM64 + Cloudflare)](./docs/deploy-stb-vercel.md)
- [Aturan Proyek & Guardrails](./AGENTS.md)
