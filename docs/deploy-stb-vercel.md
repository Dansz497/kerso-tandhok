# Panduan Deploy Produksi (Opsi A: Hybrid Vercel + STB Debian ARM64 + Cloudflare)

Arsitektur produksi resmi **Kerso Tandhok** (biaya server **$0/bln**, cukup 1 domain murah di Cloudflare DNS):

| Komponen | Lokasi | URL Produksi (Contoh) |
| :--- | :--- | :--- |
| Frontend PWA & Admin (`apps/frontend`, Next.js) | **Vercel** (Hobby Gratis) | `https://example.com` |
| Backend HTTP API (`apps/backend`, Rust) | **STB Debian ARM64** (Docker `:8000`) | `https://api.example.com` |
| Reverb WebSocket Admin (`private-admin.orders`) | **STB Debian ARM64** (Docker `:8080`) | `wss://ws.example.com` |
| Queue Worker & Durable Workflows (`queue:work`) | **STB Debian ARM64** (Docker internal) | — |
| Database PostgreSQL 16 | **STB Debian ARM64** (Docker `127.0.0.1:5432`) | — |
| HTTPS / WSS Tunnel (tanpa Nginx & tanpa IP publik) | **Cloudflare Tunnel (`cloudflared`)** | Otomatis TLS |
| Media Foto Menu (`FILESYSTEM_DISK=s3`) | **Cloudflare R2** (`kerso-tandhok-media`) | `https://media.example.com` / `r2.dev` |

> **Prasyarat wajib:**
> - **1 domain aktif** yang nameserver-nya dikelola di **Cloudflare DNS** (penting agar `example.com` dan `api.example.com` berbagi 1 root domain -> cookie sesi `SameSite=Lax` dengan `SESSION_DOMAIN=.example.com` lancar).
> - **STB Debian Linux ARM64** (Armbian/Debian 12+, RAM minimal 2 GB direkomendasikan) sudah terpasang Docker Engine & Docker Compose plugin.
> - **Jangan compile Rust di STB** (RAM 1–2 GB berisiko OOM). Build image `linux/arm64` di laptop Windows lalu salin ke STB.

---

## 1. Build image ARM64 di laptop Windows

Pastikan Docker Desktop di Windows sedang menyala (mendukung `buildx` multi-arch QEMU):

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend

# Build image linux/arm64 dan simpan sebagai file .tar siap pindah ke STB
docker buildx build `
  --platform linux/arm64 `
  -t kerso-tandhok-backend:arm64 `
  --output type=docker,dest=kerso-tandhok-backend-arm64.tar `
  .
```

Salin file yang diperlukan ke STB (ganti `<user>@<ip-stb>` dengan SSH STB Anda):

```powershell
ssh <user>@<ip-stb> "mkdir -p /opt/kerso-tandhok/scripts"

scp kerso-tandhok-backend-arm64.tar `
    docker-compose.prod.yml `
    .env.production.example `
    <user>@<ip-stb>:/opt/kerso-tandhok/

scp scripts/backup-postgres.sh <user>@<ip-stb>:/opt/kerso-tandhok/scripts/
```

*(Opsional: hapus file `kerso-tandhok-backend-arm64.tar` di laptop setelah selesai `scp`.)*

---

## 2. Buat Cloudflare Tunnel (tanpa Nginx & tanpa port forwarding)

1. Buka [Cloudflare Zero Trust Dashboard](https://one.dash.cloudflare.com/) -> **Networks -> Tunnels -> Create a tunnel**.
2. Pilih **Cloudflared** -> nama tunnel: `kerso-tandhok-stb` -> **Save tunnel**.
3. Salin **`TUNNEL_TOKEN`** (bagian token panjang setelah `--token`) untuk diisi ke `CLOUDFLARE_TUNNEL_TOKEN` di `.env.production`.
4. Di tab **Public Hostname**, tambahkan **2 rute** (ganti `example.com` dengan domain Anda):

| Subdomain / Domain | Service Type | Service URL (Internal Docker) |
| :--- | :--- | :--- |
| `api.example.com` | `HTTP` | `http://backend:8000` |
| `ws.example.com` | `HTTP` | `http://reverb:8080` |

*(Cloudflare Tunnel otomatis menangani HTTPS & WebSocket upgrade `wss://` pada port `443`.)*

---

## 3. Siapkan STB Debian & jalankan seluruh service backend

Masuk SSH ke STB:

```bash
ssh <user>@<ip-stb>
cd /opt/kerso-tandhok

# 1. Load Docker image ARM64 yang sudah di-build dari laptop
docker load -i kerso-tandhok-backend-arm64.tar
rm -f kerso-tandhok-backend-arm64.tar

# 2. Buat .env.production dari template
cp .env.production.example .env.production

# 3. Generate APP_KEY produksi baru (salin output base64:... ke APP_KEY)
docker run --rm kerso-tandhok-backend:arm64 /app/backend key:generate --show

# 4. Edit .env.production (isi APP_KEY, domain, password DB, REVERB_*, R2, Google OAuth, CLOUDFLARE_TUNNEL_TOKEN)
nano .env.production
```

Variabel wajib yang harus disesuaikan di `/opt/kerso-tandhok/.env.production`:
- `APP_URL=https://api.<domain>`
- `FRONTEND_URL=https://<domain>`
- `CORS_ALLOWED_ORIGINS=https://<domain>`
- `TRUSTED_PROXIES=127.0.0.1,::1,172.16.0.0/12` *(isi khusus IP/CIDR proxy lokal `cloudflared` & bridge Docker; jangan pakai `*` agar `X-Forwarded-For` tidak bisa dipalsukan klien internet)*
- `SESSION_DOMAIN=.<domain>`, `SESSION_SECURE_COOKIE=true`, `SESSION_SAME_SITE=lax`
- `POSTGRES_PASSWORD` & `DATABASE_URL=postgres://postgres:<password>@postgres:5432/kerso_tandhok`
- `REVERB_APP_KEY`, `REVERB_APP_SECRET` (acak baru, berbeda dari dev lokal!)
- `REVERB_HOST=reverb`, `REVERB_PORT=8080`, `REVERB_SCHEME=http` *(publish internal Docker)*
- `REVERB_PUBLIC_HOST=ws.<domain>`, `REVERB_PUBLIC_PORT=443`, `REVERB_PUBLIC_SCHEME=https` *(dikembalikan ke browser Admin)*
- `REVERB_APP_ALLOWED_ORIGINS=<domain>`
- `CLOUDFLARE_TUNNEL_TOKEN=<token-tunnel>`
- `FILESYSTEM_DISK=s3` + seluruh `AWS_*` Cloudflare R2
- `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_REDIRECT_URI=https://api.<domain>/auth/google/callback`

Nyalakan stack produksi (migrasi & seeder jalan otomatis sebelum backend menyala):

```bash
docker compose --env-file .env.production -f docker-compose.prod.yml up -d

# Pastikan seluruh container healthy & running
docker compose --env-file .env.production -f docker-compose.prod.yml ps
```

Buat akun admin produksi pertama (tanpa hardcode kredensial):

```bash
docker exec -it kerso-tandhok-prod-backend /app/backend admin:create
```

Verifikasi live dari publik:
- `https://api.<domain>/up` -> `200 OK`
- `https://api.<domain>/api/store` -> `200 OK` (`google_configured: true`)
- `https://ws.<domain>/up` -> `200 OK`

---

## 4. Aktifkan backup harian PostgreSQL di STB

```bash
chmod +x /opt/kerso-tandhok/scripts/backup-postgres.sh

# Uji backup sekali sekarang
/opt/kerso-tandhok/scripts/backup-postgres.sh

# Jadwalkan tiap pukul 02:30 WIB (simpan 14 hari terakhir)
(crontab -l 2>/dev/null; echo "30 2 * * * /opt/kerso-tandhok/scripts/backup-postgres.sh >> /var/log/kerso-backup.log 2>&1") | crontab -
```

*(Sangat disarankan menyalin folder `/opt/kerso-tandhok/backups` secara berkala ke penyimpanan di luar STB, misalnya lewat `rclone` ke bucket R2 privat terpisah.)*

---

## 5. Deploy frontend (`apps/frontend`) ke Vercel

1. Push repositori ke GitHub (pastikan `.env`, `.env.production`, `.env.local`, dan `laravel-cli-installer.ps1` tidak ikut ter-commit).
2. Di [Vercel Dashboard](https://vercel.com/) -> **Add New -> Project** -> pilih repo `kerso-tandhok`.
3. Set **Root Directory** = `apps/frontend` (Framework Preset: **Next.js**).
4. Isi **Environment Variables** produksi di Vercel:

| Variabel | Nilai |
| :--- | :--- |
| `NEXT_PUBLIC_API_URL` | `https://api.<domain>` |
| `NEXT_PUBLIC_REVERB_HOST` | `ws.<domain>` |
| `NEXT_PUBLIC_REVERB_PORT` | `443` |
| `NEXT_PUBLIC_REVERB_SCHEME` | `https` |
| `NEXT_PUBLIC_REVERB_APP_KEY` | *(sama persis dengan `REVERB_APP_KEY` di `.env.production` STB)* |

5. Klik **Deploy**, lalu di **Project Settings -> Domains** tambahkan domain utama `https://<domain>` (tambahkan record DNS `A`/`CNAME` di Cloudflare DNS sesuai instruksi Vercel).

---

## 6. Perbarui Google OAuth & verifikasi akhir

1. Buka [Google Cloud Console — Credentials](https://console.cloud.google.com/apis/credentials) -> buka OAuth Client Anda:
   - Tambah **Authorized JavaScript origins:** `https://<domain>`, `https://api.<domain>`
   - Tambah **Authorized redirect URIs:** `https://api.<domain>/auth/google/callback`
   - Klik **Save** (dan ubah status OAuth consent screen ke **In production** saat siap dipakai pelanggan umum).
2. **Checklist UAT Produksi:**
   - Buka `https://<domain>/admin` -> login akun admin produksi -> pastikan badge **Terhubung** (`wss://ws.<domain>`) aktif.
   - Isi pengaturan warung (koordinat GPS, jam buka, nomor WA) + tambah menu & upload foto -> pastikan foto muncul dari R2.
   - Buka `https://<domain>/promo` -> uji **Masuk dengan Google** -> pastikan balik ke `https://<domain>/promo?auth=success` dalam kondisi login.
   - Cabut lalu colok ulang listrik STB -> pastikan seluruh container Docker + `cloudflared` hidup kembali otomatis.
