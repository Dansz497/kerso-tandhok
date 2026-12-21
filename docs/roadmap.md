# Roadmap Pengembangan — Kerso Tandhok

- **Tanggal Pembaruan:** 2026-12-20 (Checkpoint Akhir Sesi)
- **Fokus Saat Ini:** **Fase 1 (Backend M1.1–M1.5) SELESAI (28/28 tes lulus)** dan **Fase 2 (Frontend `apps/frontend` Next.js) tersambung lokal**. Prioritas sesi berikutnya: **Fase 3 — `[REQ-004]` Adapter Sandbox Midtrans**, pembuatan akun admin + data nyata lokal, dan uji E2E sungguhan.
- **Prinsip Utama:** Jangan *overbuild*. Selesaikan alur transaksi inti 1 warung secara stabil sebelum membangun fitur pasca-MVP (`apps/mobile`, `Kerso Topup`, 3D Mascot).

---

## 1. Peta Fase Keseluruhan

```mermaid
flowchart LR
    F0["Fase 0: Desain, Brand & Fondasi (SELESAI)"] --> F1["Fase 1: Backend M1.1–M1.5 (SELESAI)"]
    F1 --> F2["Fase 2: Frontend PWA & Admin (TERSAMBUNG LOKAL)"]
    F2 --> F3["Fase 3: Midtrans Sandbox [REQ-004], Data [TBD] & UAT (BERIKUTNYA)"]
    F3 --> F4["Fase 4: Post-MVP (Mobile, Kerso Topup, 3D)"]
```

---

## 2. Rincian Fase & Milestone

### Fase 0 — Produk, Desain Figma, Brand & Fondasi Backend (`SELESAI`)

| Deliverable | Status | Bukti / Lokasi |
| :--- | :--- | :--- |
| Spesifikasi produk & aturan bisnis tunggal | Selesai | [AGENTS.md](../AGENTS.md), [docs/prd.md](prd.md) |
| Brand mark SVG (`mark.svg`, `wordmark.svg`, `favicon.svg`) | Selesai (tervalidasi) | `brand/` |
| Desain Figma 5 halaman (`01`–`05`: Design System, Components, Reference, MVP 8 layar, Responsive Web & Admin) | Draft selesai (masih boleh iterasi) | Figma `vvWSee8bJtfSFK9WDs0UtD` |
| Setup toolchain Windows (`Rust 1.100.1`, MSVC 2022, `laravel-cli 0.5.5`) | Selesai | Mesin lokal |
| Monorepo `apps/backend` (Laravel for Rust `0.4` + `reverb` + `s3`) | Selesai | [apps/backend/Cargo.toml](../apps/backend/Cargo.toml) |
| Docker PostgreSQL 16 terisolasi (`name: kerso-tandhok`) | Selesai & sehat | [apps/backend/docker-compose.yml](../apps/backend/docker-compose.yml) |
| 11 migrasi PostgreSQL + 7 model Rust + seeder `settings` + channel `private-admin.orders` | Selesai (`clippy` 0 warning, `cargo test` 6/6 lulus) | `apps/backend/database/migrations/`, `apps/backend/src/models/`, `apps/backend/tests/schema.rs` |

---

### Fase 1 — MVP Backend API & Durable Workflows (`apps/backend`) — `SELESAI (28/28 TES LULUS)`

Target: Seluruh kontrak JSON API, aturan bisnis transaksi, timer pembayaran 10 menit + grace period, instruksi bayar `[REQ-003]`, auth admin `[REQ-002]`, auth member M1.5, dan broadcast WebSocket Admin teruji end-to-end dengan `#[laravel::test]` (**14 migrasi aktif**, `clippy` 0 warning, **28/28 tes lulus**).

| Milestone | Ruang Lingkup | Kriteria Selesai (DoD) |
| :--- | :--- | :--- |
| **M1.1 — Katalog Dinamis & Pengaturan Warung** | `GET /api/store`, `GET /api/menus` (`?category=makanan\|minuman`), CRUD admin untuk `menus`, `menu_variants`, stok (`is_available`), `settings` (toggle `is_open`, koordinat, radius, jam buka, WA), serta upload foto ke disk `public`/`local` (siap switch ke R2 `s3`) | Admin dapat menambah menu ke-5+ beserta varian tanpa ubah kode; katalog publik menampilkan urutan & filter benar |
| **M1.2 — Ongkir, Guest Checkout & Ticketing Antrean** | `POST /api/delivery-quotes` (`Rp4.000/km` tanpa `ceil`, deteksi `> 4 km`), `POST /api/orders` (Guest & Member, server-side pricing, rate limit), `GET /api/orders/{public_token}`, alur `Pickup + Bayar di Tempat` langsung `pesanan_dibuat`, nomor tiket `#XXX` atomik, dan waiting count hanya untuk `queue_kind = now` | Tes memverifikasi `10m=Rp40`, `500m=Rp2.000`, `1km=Rp4.000`, `4km=Rp16.000`, `4001m` memicu `is_out_of_radius`, dan `scheduled_pickup` tidak ikut menghitung *"X orang menunggu"* |
| **M1.3 — Durable Workflows Timer & Payment Webhook** | Tambah migrasi `laravel::workflow::tables!()`, bangun `AwaitOrderPayment` (`10m + grace 2m`), endpoint webhook terverifikasi + idempoten (`POST /api/webhooks/payments/{provider}`), auto-`kedaluwarsa`, dan flag `needs_admin_review` (`Perlu Cek Admin`) untuk pembayaran terlambat | Uji `app.travel(...)` membuktikan expire otomatis, webhook menit ke-11 tetap diterima, dan webhook menit ke-13 memicu `needs_admin_review` + alert Admin |
| **M1.4 — `+ Tambah Pesanan`, Ganti Metode & Admin Real-Time** | `POST /api/orders/{public_token}/addons` (tiket sama hanya untuk `pesanan_dibuat` + metode online sama), `POST /api/orders/{public_token}/fulfillment-switches` (`Pickup -> Antar` dengan workflow `AwaitDeliverySwitchPayment` 10m auto-revert; `Antar lunas -> Pickup` flag refund tunai; lock mutlak saat `proses_pengantaran`+), `PATCH /api/admin/orders/{order}/status`, `PATCH /api/admin/orders/{order}/out-of-radius`, serta broadcast Reverb `private-admin.orders` | Uji `broadcast::fake()` membuktikan order `menunggu_pembayaran` tidak pernah dibroadcast; order valid, `"Tambahan item"`, `Perlu Cek Admin`, dan ganti metode terkirim hanya ke `private-admin.orders` |
| **M1.5 — Auth Ringan Member (Opsional)** | Login Google 1-tap (`laravel::auth::social`) dan alur OTP WhatsApp (rate-limited) + `GET /api/me/orders` + klaim promo member | Guest tetap bisa checkout penuh tanpa login; member bisa login dan melihat riwayat |

---

### Fase 2 — MVP Frontend PWA Mobile-First & Dashboard Admin (`apps/frontend`) — `TERSAMBUNG LOKAL (CODEX)`

> **Status per 2026-12-20:** `apps/frontend` (Next.js + TypeScript) sudah terpasang di `http://127.0.0.1:3000`, tersambung ke backend lokal (`http://127.0.0.1:8000` & Reverb `ws://127.0.0.1:8080`), dan lulus build, lint, 3 tes unit, serta uji browser terisolasi (katalog, checkout tunai, tiket, add-on pending, instruksi bayar Snap/QRIS/VA, member OTP/riwayat, sesi admin, dan koneksi WebSocket Reverb). Tinggal uji dengan akun admin sungguhan, data menu riil, dan Midtrans Sandbox `[REQ-004]`.

| Milestone | Ruang Lingkup | Kriteria Selesai (DoD) |
| :--- | :--- | :--- |
| **M2.1 — Inisialisasi `apps/frontend`** | Setup Next.js (TypeScript) + Tailwind + desain token palet Kerso Tandhok (`#211811`, `#432B14`, `#E6A117`, `#117A5B`, `#FDFEFE`, `Plus Jakarta Sans`), integrasi `brand/mark.svg` & `favicon.svg`, serta client API bertipe | Build produksi lulus, responsive 393px / 768px / 1440px bebas overflow |
| **M2.2 — Alur Pesan Pelanggan (Guest-First)** | Home katalog dinamis + tab `Semua \| Makanan \| Minuman`, Sheet varian & catatan, Keranjang + izin GPS + kalkulasi ongkir otomatis, Checkout Guest (Nama + WA), layar `Menunggu Pembayaran` (countdown 10 menit), serta layar Status Tiket (`#XXX`, *"X orang menunggu"*, `localStorage`, salin link WA, `+ Tambah Pesanan`, Ganti Metode, Edge Cases `> 4 km` & tutup warung) | Pelanggan *gaptek* dapat menyelesaikan order dari buka browser hingga melihat nomor tiket dengan tombol `>= 44pt` dan copy Bahasa Indonesia lugas |
| **M2.3 — Dashboard Admin 1 Halaman** | Koneksi Laravel Echo ke Reverb `private-admin.orders` (`WS CONNECTED`), daftar pesanan terpisah (`Antrean Sekarang` vs `Pickup Terjadwal`), badge alert (`Tambahan item`, `Perlu Cek Admin`, `> 4 km`, `Refund Ongkir Tunai`), tombol ubah 4 status, toggle Buka/Tutup, dan CRUD menu/varian/stok dinamis | Order baru masuk otomatis tanpa refresh halaman; admin bisa menambah menu baru dan langsung muncul di halaman pelanggan |
| **M2.4 — PWA & Login Member** | Manifest PWA, instalabilitas ringan browser, prompt izin notifikasi FCM, dan sheet Login Ringan (`Daftar Member` via OTP WA / Google 1-tap) | Promo bar atas tetap ringkas (`Daftar Member` / teaser pasif `Kerso Topup segera`) |

---

### Fase 3 — Integrasi Produksi, Midtrans Sandbox `[REQ-004]`, Data `[TBD]` & Peluncuran MVP — `PRIORITAS BERIKUTNYA`

| Milestone | Ruang Lingkup | Pemilik / Dependensi |
| :--- | :--- | :--- |
| **M3.1 — Pengisian Data Operasional `[TBD]`** | Harga final Soto/Kopi/Teh/Es Jeruk + paket hemat, koordinat GPS warung, jam buka, nomor WA admin, foto asli warung & 4 menu, keputusan final `max_add_on_count` & `daily_ticket_reset` | Pemilik warung |
| **M3.2 — Setup Cloud & Gateway (Midtrans Dipilih)** | **`[REQ-004]` Adapter Sandbox Midtrans** (Snap Redirect `checkout_url` + QRIS/VA & webhook verifikasi Server Key untuk order awal, `pending_addon`, dan `Pickup -> Antar`), lalu produksi Midtrans, Google OAuth, provider OTP WA, bucket publik + API Token **Cloudflare R2** (`FILESYSTEM_DISK=s3`), **Firebase (FCM)**, dan opsional workflow **n8n** | Pemilik + Antigravity/Codex |
| **M3.3 — Deployment & UAT** | Deploy `apps/backend` + managed PostgreSQL (Neon / Supabase) + Reverb server, deploy `apps/frontend` (Vercel / CF Pages), lalu UAT transaksi nyata (QRIS Rp asli, uji `Antar <= 4 km`, `> 4 km`, `Pickup`, `+ Tambah Pesanan`, ganti metode, timeout 10 menit, dan uji pelanggan *gaptek*) | Semua |

---

### Fase 4 — Pasca-MVP (*Soon* — Ditunda Sampai Transaksi Inti Stabil)

Item berikut **sengaja tidak dikerjakan pada Fase 1–3**:

1. **Aplikasi Mobile (`apps/mobile`):** Evaluasi setelah adopsi PWA diukur (untuk menghindari hambatan install APK bagi pelanggan awal).
2. **Kerso Topup:** Fitur saldo / top-up (pada MVP hanya berupa teaser teks pasif di promo bar atas).
3. **3D Design / Mascot 3D Kerso Tandhok:** Pengayaan visual 3D setelah alur transaksi dan operasional dapur berjalan stabil.

---

## 3. Dependensi & Risiko Utama

| Risiko / Hambatan | Dampak | Mitigasi |
| :--- | :--- | :--- |
| Data `[TBD]` (harga, koordinat, payment gateway) belum final | Memblokir peluncuran Fase 3, bukan Fase 1–2 | Seluruh parameter disimpan dinamis di tabel `settings` dan `menus`; Payment Gateway dipisahkan di belakang interface service + mock/sandbox |
| Perubahan desain Figma saat backend dibangun | Risiko perubahan bentuk response UI | Kunci kontrak data domain inti dulu (skema sudah stabil di `apps/backend`), jaga handler tetap tipis agar mudah disesuaikan |
| Pelanggan salah bayar atau transfer di menit terakhir | Sengketa uang jika langsung dianggap hangus | Terapkan grace period server `1–2 menit` + flag `needs_admin_review` (`Perlu Cek Admin`) untuk setiap webhook terlambat |
| Spam checkout membanjiri layar dapur admin | Operasional warung terganggu | Rate limiting + WebSocket khusus Admin (`private-admin.orders`) + pesanan `menunggu_pembayaran` tidak pernah masuk antrean dapur |
