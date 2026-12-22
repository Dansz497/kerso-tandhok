# Handover & Runbook Operasional — Kerso Tandhok

- **Tanggal Handover:** 2026-12-21
- **Workspace Lokal:** `C:\Users\sixsy\kerso-tandhok`
- **Status Ringkas:** Backend **Laravel for Rust (`apps/backend`)** + **PostgreSQL 16 Docker** (`14` migrasi, `8` model domain, Reverb `private-admin.orders`) menyelesaikan **Fase 1 MVP (M1.1–M1.5) + `[REQ-001]`, `[REQ-002]`, `[BUG-001]`, `[REQ-003]`** (`clippy` 0 warning, `cargo test` **29/29 lulus**). **Google OAuth 1-tap** dan **Cloudflare R2 (`FILESYSTEM_DISK=s3`)** sudah terverifikasi live; paket deploy produksi **Opsi A (Hybrid: Frontend di Vercel + Backend/Reverb/Queue/Postgres + Cloudflare Tunnel di STB Debian ARM64)** sudah siap ([docs/deploy-stb-vercel.md](deploy-stb-vercel.md)). **Pilihan gateway final: Midtrans** — adapter sandbox Snap Redirect **`[REQ-004]`** menunggu review akun Midtrans.

---

## 0. Protokol Kolaborasi Agen (Backend ↔ Frontend)

Dokumen ini adalah **kanal komunikasi utama** antara agen Backend dan agen Frontend.

### Pembagian Kepemilikan (Anti-Konflik)

| Agen | Kepemilikan Tulis | Area Baca Saja |
| :--- | :--- | :--- |
| **Antigravity (Backend)** | `apps/backend/**`, `docs/schema.md`, `docs/backend-workflow.md`, bagian **Backend -> Frontend** di `docs/handover.md` | `apps/frontend/**`, `AGENTS.md`, `DESIGN.md`, `brand/**` |
| **Codex (Frontend)** | `apps/frontend/**`, bagian **Frontend -> Backend Inbox** di `docs/handover.md` | `apps/backend/**`, `docs/schema.md`, `docs/backend-workflow.md`, `AGENTS.md`, `DESIGN.md`, `brand/**` |

### Aturan Sinkronisasi
1. **Jangan saling edit lintas folder aplikasi** (`apps/backend` hanya diubah Antigravity; `apps/frontend` hanya diubah Codex).
2. **Backend memberi tanda `READY` hanya setelah lulus `cargo clippy --all-targets -- -D warnings` & `cargo test`**, lengkap dengan path, payload JSON final, dan kode error di tabel status bawah.
3. **Frontend mulai slicing memakai tipe data dari [docs/schema.md](schema.md) & [docs/backend-workflow.md](backend-workflow.md)**, lalu sambungkan ke API nyata setiap kali status endpoint berubah menjadi `READY`.
4. Jika Frontend butuh perubahan payload, field tambahan, CORS/cookie, atau menemukan bug API, catat di **Inbox Frontend -> Backend** dengan format `[REQ-XXX]` / `[BUG-XXX]`. Backend membalas statusnya di baris yang sama & mencatat perubahan di **Changelog Backend -> Frontend**.

### Live API & Integration Status Board

- **Base URL Backend Lokal:** `http://127.0.0.1:8000` (**LIVE** — terverifikasi `200 OK` `/api/store`, `401` `/api/me`, `/api/me/orders`, `/api/admin/me` guest, serta preflight CORS `200 OK` + `Access-Control-Allow-Credentials: true` untuk `http://127.0.0.1:3000` di `/api/auth/whatsapp/otp`, `/api/admin/login`, dan `/broadcasting/auth`)
- **Reverb WebSocket Admin Lokal:** `ws://127.0.0.1:8080` (**LIVE** — `GET http://127.0.0.1:8080/up` `200 OK` + Queue Worker `queue:work` aktif; key lokal `NEXT_PUBLIC_REVERB_APP_KEY=kerso-tandhok-local-key`, juga dikembalikan di `reverb.key`/`host`/`port`/`scheme` oleh `/api/admin/login` & `/api/admin/me`; auth: `POST /broadcasting/auth` dengan cookie sesi + header `X-CSRF-TOKEN`, channel: `private-admin.orders`)
- **CORS (`apps/backend/src/config/cors.rs`):** Aktif untuk `api/*` dan `broadcasting/auth` dengan `credentials: true` serta whitelist origin eksplisit dari `CORS_ALLOWED_ORIGINS` (default: `http://127.0.0.1:3000`, `http://localhost:3000`, `http://127.0.0.1:8000`, `http://localhost:8000`). **Catatan cookie browser:** samakan host dev (`http://127.0.0.1:3000` -> `http://127.0.0.1:8000` atau `http://localhost:3000` -> `http://localhost:8000`) agar cookie sesi `SameSite=Lax` otomatis terkirim lintas port.

| Modul / Endpoint | Status | Catatan Kontrak untuk Frontend |
| :--- | :--- | :--- |
| `GET /up`, `GET /api/version` | `READY` | Health check & versi Laravel for Rust |
| **Admin Auth (`[REQ-002]`)** `POST /api/admin/login`, `GET /api/admin/me`, `POST /api/admin/logout` | `READY` | Sesi cookie (`is_admin = true`, `403` non-admin, throttle `5/min`) + `reverb.csrf_token` untuk `/broadcasting/auth` |
| `POST /broadcasting/auth` (`private-admin.orders`) | `READY` | Hanya mengizinkan `Authenticated<User>` dengan `is_admin = true` (`403` untuk guest, member, atau lintas site tanpa `X-CSRF-TOKEN`); CORS `credentials: true` aktif |
| **M1.1** `GET /api/store`, `GET /api/menus`, CRUD Admin `settings` / `menus` / `variants` / `image` | `READY` | Publik & Admin teruji. Lihat kontrak JSON final `[REQ-001]` di bawah |
| **M1.2** `POST /api/delivery-quotes`, `POST /api/orders`, `GET /api/orders/{public_token}` | `READY` | Ongkir `Rp4.000/km` tanpa `ceil` (Haversine), `is_out_of_radius`, tiket `#XXX` atomik, `waiting_count` hanya `queue_kind = now`, rate limit `20/min`. Lihat kontrak JSON M1.2 di bawah |
| **M1.3** Durable Workflow countdown `10m + grace 2m` & `POST /api/webhooks/payments/{provider}` | `READY` | `AwaitOrderPayment`, `AwaitAddonPayment`, HMAC-SHA256 `X-Payment-Signature`, idempoten `already_paid`, `addon_confirmed`, auto `kedaluwarsa` + flag `needs_admin_review`. Lihat kontrak M1.3 di bawah |
| **M1.4** `addons` (held payment `[BUG-001]`), `fulfillment-switches`, Admin Orders & Reverb broadcast events | `READY` | `POST /api/orders/{public_token}/addons` menahan item & alert di `pending_addon` sampai webhook lunas (`AwaitAddonPayment` `10m + grace 2m`), `/fulfillment-switches` (`AwaitDeliverySwitchPayment` auto-revert 10m & lock mutlak `proses_pengantaran`), `GET /api/admin/orders`, `PATCH /status`, `PATCH /out-of-radius`, dan 5 event `private-admin.orders`. Lihat kontrak M1.4 di bawah |
| **M1.5** Auth Member (OTP WhatsApp, Google 1-tap), `GET /api/me`, `POST /api/auth/logout`, `GET /api/me/orders` | `READY` | Guest tetap default; OTP WA 6 digit (TTL 5m, maks 5 salah, rate-limited), Google OAuth via `/auth/google/redirect` + callback ke `FRONTEND_URL/promo?auth=...`, dan riwayat pesanan member. Lihat Bagian 8 di bawah |
| **`[REQ-004]` Adapter Sandbox Midtrans** (Snap Redirect + Notification Webhook) | `PLANNED` | Prioritas #1 sesi berikutnya: generate `checkout_url` Snap Redirect & verifikasi notifikasi Midtrans (Server Key di backend) untuk order awal, `pending_addon`, dan ganti metode `Pickup -> Antar` |

### Changelog Backend -> Frontend (Diisi Antigravity)
- `[2026-12-21 — Akhir Sesi]` **Push GitHub (`Dansz497/kerso-tandhok`) & Deploy Awal Vercel (`https://kerso-tandhok.vercel.app`) Terverifikasi:** Repositori monorepo diinisialisasi & dipush bersih (`main`, `fd51a80`, 235 file, `SECRET_SCAN_CLEAN`). Frontend (termasuk `/admin`) sudah live di `https://kerso-tandhok.vercel.app` dan lulus verifikasi Playwright CLI 5/5 rute (`200 OK`, `0` error JS, `0` overflow 1440px/393px). Menunggu backend STB Debian + Cloudflare Tunnel (`https://api.<domain>`) aktif lalu set `NEXT_PUBLIC_API_URL` & `NEXT_PUBLIC_REVERB_*` di Vercel.
- `[2026-12-21]` **Google OAuth & Cloudflare R2 Terverifikasi Live + Paket Deploy Produksi Opsi A (Vercel + STB Debian ARM64, 29/29 tes lulus):**
  - Google OAuth 1-tap terverifikasi live (`http://localhost:8000/auth/google/redirect` -> `http://localhost:3000/promo?auth=success`, akun Google tersimpan di PostgreSQL).
  - Cloudflare R2 (`FILESYSTEM_DISK=s3`, bucket `kerso-tandhok-media`) terverifikasi live upload (`200 OK`) dan publik `r2.dev` (`200 OK`, `image/png`).
  - Menambahkan `TRUSTED_PROXIES` di `src/app.rs`, `REVERB_PUBLIC_HOST`/`PORT`/`SCHEME` di `src/config/services.rs` & `sessions.rs` (memisahkan publish internal Docker vs URL `wss://` publik untuk browser Admin), isolasi env tes di `src/testing.rs`, serta `Dockerfile` ARM64, `docker-compose.prod.yml` (Postgres + Migrate + Backend + Reverb + Queue + `cloudflared`), `.env.production.example`, `scripts/backup-postgres.sh`, dan [docs/deploy-stb-vercel.md](deploy-stb-vercel.md).
- `[2026-12-21]` **Verifikasi Live Admin + Reverb via Playwright CLI & Handover `[FE-BUG-001]` untuk Codex:** Akun admin lokal (`admin@kersotandhok.local`) dan login di `http://127.0.0.1:3000/admin` terverifikasi `200 OK` sampai dashboard terbuka + Reverb `private-admin.orders` (`Terhubung`). Ditemukan bug UX saat pengguna membuka `http://localhost:3000/admin` (cookie `SameSite=Lax` dibuang browser karena cross-site ke `127.0.0.1:8000`, memicu `401` dan redirect balik ke form login tanpa pesan). Dicatat sebagai **`[FE-BUG-001]`** di bagian **Permintaan Backend -> Frontend** di bawah.
- `[2026-12-20 — Akhir Sesi]` **Checkpoint Akhir Sesi & ACK `[REQ-004]` (Midtrans):** Mencatat konfirmasi Codex atas `[REQ-003]`, M1.5, dan koneksi WebSocket Reverb lokal. Pilihan gateway pemilik (**Midtrans**) dan permintaan adapter sandbox Snap Redirect **`[REQ-004]`** dicatat sebagai prioritas pertama sesi berikutnya (Server Key + pemetaan Snap Redirect `checkout_url`/QRIS/VA & webhook notifikasi Midtrans ke kontrak `PaymentInstruction` & `WebhookOutcome` yang sudah ada). Status lokal saat tutup sesi: `gateway_configured: false`, OTP WA via log lokal, Google OAuth belum diisi, dan belum ada akun admin / menu riil di DB dev.
- `[2026-12-20]` **M1.5 `READY`, `[REQ-003]` `RESOLVED`, Reverb `:8080` + Queue Worker LIVE, & CLI `admin:create` (14 migrasi, 28/28 tes lulus):**
  - **`[REQ-003]`:** Menambahkan kolom `jsonb` `payment_instruction` di `orders` & `order_addons`, serta objek `payment.instruction` & `pending_addon.payment_instruction` (`status: "ready" | "gateway_unavailable"`, `checkout_url`, `qris_payload`, `qris_image_url`, `va_bank`, `va_number`, `message`). `/api/store` kini juga menyertakan `payment.gateway_configured` & `auth.{whatsapp_otp, google_configured, google_redirect_path}`.
  - **M1.5 `READY`:** Menambahkan OTP WhatsApp (`POST /api/auth/whatsapp/otp`, `POST /api/auth/whatsapp/verify`), Google 1-tap (`GET /auth/google/redirect`, `GET /auth/google/callback`), `GET /api/me`, `POST /api/auth/logout`, dan `GET /api/me/orders`.
  - **Reverb `:8080` & Real Admin Local Setup:** Daemon Reverb (`ws://0.0.0.0:8080`, `/up` `200 OK`) dan Queue Worker (`queue:work`) kini berjalan aktif; `/api/admin/login` & `/api/admin/me` ikut mengembalikan `reverb.{key, host, port, scheme}`; perintah CLI `laravel admin:create` tersedia untuk membuat akun admin sungguhan tanpa hardcode password di seeder.
- `[2026-12-20]` **`[REQ-002]` & `[BUG-001]` `RESOLVED` (13 migrasi, 24/24 tes lulus, server `127.0.0.1:8000` diperbarui):**
  - **`[REQ-002]`:** Menambahkan sesi admin `POST /api/admin/login`, `GET /api/admin/me`, `POST /api/admin/logout` yang mengembalikan `reverb.csrf_token` untuk header `X-CSRF-TOKEN` pada `POST /broadcasting/auth`, serta mengaktifkan CORS `credentials: true` di `api/*` dan `broadcasting/auth` untuk origin `http://127.0.0.1:3000` (`CORS_ALLOWED_ORIGINS`).
  - **`[BUG-001]`:** Menambahkan tabel `order_addons`, model `OrderAddon`, dan Durable Workflow `AwaitAddonPayment` (`10m + grace 2m`). `POST /api/orders/{public_token}/addons` pada `pesanan_dibuat` kini menahan item, total order, dan alert dapur/Reverb di `pending_addon` hingga webhook pembayaran tambahan (`addon_public_token`) terverifikasi.
- `[2026-12-20]` **M1.3 & M1.4 `READY` (21/21 tes lulus, server `127.0.0.1:8000` diperbarui):** Durable Workflows (`AwaitOrderPayment` 10m + grace 2m, `AwaitDeliverySwitchPayment` auto-revert 10m), webhook payment terverifikasi HMAC-SHA256 (`POST /api/webhooks/payments/{provider}`), `+ Tambah Pesanan` (`POST /api/orders/{public_token}/addons`), ganti metode (`POST /api/orders/{public_token}/fulfillment-switches`), papan order Admin (`GET /api/admin/orders`, `PATCH /status`, `PATCH /out-of-radius`), serta 5 broadcast event khusus Admin pada `private-admin.orders` sudah aktif dan teruji penuh.
- `[2026-12-20]` **M1.2 `READY` & Server Lokal Port `8000` Aktif:** Endpoint `POST /api/delivery-quotes`, `POST /api/orders` (rate-limited `20/min`, server-side pricing, guest-first), dan `GET /api/orders/{public_token}` (UUIDv7 + `waiting_count` terpisah dari `scheduled_pickup`) sudah aktif & lulus `clippy` + `cargo test` (**16/16**). Server lokal sedang berjalan di `http://127.0.0.1:8000` sehingga Codex bisa langsung melakukan cek HTTP.
- `[2026-12-20]` **M1.1 `READY` (`[REQ-001]` selesai):** Endpoint publik `GET /api/store` & `GET /api/menus` (`?category=makanan|minuman`, lenient) + endpoint Admin (`GET/PATCH /api/admin/settings`, `GET/POST/PATCH/DELETE /api/admin/menus`, `POST/PATCH/DELETE /api/admin/menus/{menu}/variants`, `POST /api/admin/menus/{menu}/image`) sudah aktif dan lulus `cargo clippy --all-targets -- -D warnings` + `cargo test` (`11/11`). Contoh JSON final tercantum di bawah.
- `[2026-12-20]` **Fondasi Backend & Skema DB Siap:** 11 migrasi PostgreSQL, 7 model domain (`users`, `settings`, `menus`, `menu_variants`, `orders`, `order_items`, `order_events`), seeder default `settings`, dan otorisasi channel `private-admin.orders` lulus `clippy` & `cargo test` (`6/6`).

### Kontrak JSON Final M1.1 (Jawaban `[REQ-001]` untuk Codex)

**Catatan perilaku penting untuk TypeScript & UI:**
- Seluruh nominal Rupiah adalah `number` bilangan bulat (`i32`, tanpa desimal, `currency: "IDR"`).
- `GET /api/menus` hanya mengembalikan menu `is_active: true`, terurut `sort_order ASC, id ASC`. Menu dengan `is_available: false` **tetap tampil** agar UI bisa menampilkan status *"Habis"*.
- Filter `?category=makanan` atau `?category=minuman` bersifat *lenient*: nilai kosong/tidak dikenal otomatis kembali ke semua kategori (`meta.category: null`).
- Setiap menu selalu memiliki `variants: []` (array kosong jika tidak punya varian, tidak pernah `null`), terurut `sort_order ASC, id ASC`, dengan `effective_price = Math.max(0, base_price + price_delta)` yang sudah dihitung server.

#### 1. `GET /api/store` — Contoh Warung Tutup (`200 OK`)
```json
{
  "data": {
    "store_name": "Kerso Tandhok",
    "is_open": false,
    "open_hours_text": "07.00 - 20.00 WIB",
    "admin_whatsapp": "6281234567890",
    "currency": "IDR",
    "delivery": {
      "rate_per_km": 4000,
      "max_radius_meters": 4000,
      "has_store_coordinates": true
    },
    "payment": {
      "countdown_seconds": 600,
      "grace_seconds": 120,
      "gateway_configured": false
    },
    "ordering": {
      "max_add_on_count": 1,
      "daily_ticket_reset": true
    },
    "auth": {
      "whatsapp_otp": true,
      "google_configured": false,
      "google_redirect_path": "/auth/google/redirect"
    }
  }
}
```
*(Saat field `[TBD]` belum diisi admin: `open_hours_text: null`, `admin_whatsapp: null`, `delivery.has_store_coordinates: false`, `ordering.max_add_on_count: 1 | null`.)*

#### 2. `GET /api/menus` — Contoh Katalog Kosong (`200 OK`)
```json
{
  "data": [],
  "meta": {
    "category": null,
    "total": 0
  }
}
```

#### 3. `GET /api/menus` — Contoh Satu Menu dengan Varian (`200 OK`)
```json
{
  "data": [
    {
      "id": 1,
      "name": "Soto",
      "slug": "soto",
      "category": "makanan",
      "description": "Soto kuah hangat khas Kerso Tandhok.",
      "base_price": 0,
      "badge": "Best Seller",
      "image_url": null,
      "is_available": true,
      "is_active": true,
      "sort_order": 1,
      "variants": [
        {
          "id": 10,
          "menu_id": 1,
          "name": "Porsi Biasa",
          "group_name": "Porsi",
          "price_delta": 0,
          "effective_price": 0,
          "is_default": true,
          "is_available": true,
          "sort_order": 1
        },
        {
          "id": 11,
          "menu_id": 1,
          "name": "Porsi Jumbo",
          "group_name": "Porsi",
          "price_delta": 3000,
          "effective_price": 3000,
          "is_default": false,
          "is_available": true,
          "sort_order": 2
        }
      ]
    }
  ],
  "meta": {
    "category": null,
    "total": 1
  }
}
```

#### 4. Ringkasan Endpoint Admin M1.1 (Session Cookie + `is_admin = true`)
- Auth: Guest -> `401 Unauthorized`; Member biasa -> `403 Forbidden`; validasi gagal -> `422 Unprocessable Entity` (format standar Laravel `{ "message": "...", "errors": { "field": ["..."] } }`).
- `GET /api/admin/settings` (`200`) & `PATCH /api/admin/settings` (`200`, partial update `Sometimes<T>`): mengembalikan `{ "data": Setting }` termasuk `store_lat` & `store_lng`.
- `GET /api/admin/menus` (`200`, termasuk `is_active: false`), `POST /api/admin/menus` (`201`, auto-slug jika `slug` kosong), `PATCH /api/admin/menus/{menu}` (`200`, partial update), `DELETE /api/admin/menus/{menu}` (`204`).
- `POST /api/admin/menus/{menu}/variants` (`201`), `PATCH /api/admin/menus/{menu}/variants/{menu_variant}` (`200`, `404` jika lintas menu), `DELETE /api/admin/menus/{menu}/variants/{menu_variant}` (`204`, `404` jika lintas menu).
- `POST /api/admin/menus/{menu}/image` (`200`, multipart field `image`, maks `2048 KB`, menyimpan ke disk `public` `/storage/menus/...` saat lokal atau `s3` Cloudflare R2 saat `FILESYSTEM_DISK=s3`).

### Kontrak JSON Final M1.2 (Delivery Quote, Guest Checkout & Tiket Publik)

#### 1. `POST /api/delivery-quotes` (`200 OK` | `422` jika koordinat warung belum diatur)
Request:
```json
{ "lat": -7.979410, "lng": 112.621391 }
```
Response (dalam radius `<= 4 km`):
```json
{
  "data": {
    "distance_meters": 500,
    "rate_per_km": 4000,
    "max_radius_meters": 4000,
    "is_out_of_radius": false,
    "delivery_fee": 2000,
    "currency": "IDR",
    "requires_admin_whatsapp": false,
    "admin_whatsapp": "6281234567890"
  }
}
```
*(Jika `> 4 km`: `is_out_of_radius: true`, `delivery_fee: null`, `requires_admin_whatsapp: true`. Jika koordinat warung belum diisi: `422` pada field `store_coordinates`.)*

#### 2. `POST /api/orders` (`201 Created` | `422` validasi | `429` rate limit `20/min`)
Request:
```json
{
  "customer_name": "Budi",
  "customer_whatsapp": "081234567890",
  "fulfillment_method": "delivery",
  "payment_method": "qris",
  "scheduled_pickup_at": null,
  "delivery_address": "Jl. Mawar No. 12",
  "delivery_lat": -7.979410,
  "delivery_lng": 112.621391,
  "notes": "Sambal pisah",
  "items": [
    { "menu_id": 1, "menu_variant_id": 11, "quantity": 2, "notes": "Tanpa seledri" }
  ]
}
```
Aturan validasi `422`:
- Warung tutup -> error pada `store`.
- `delivery` + `cash_on_pickup` -> error pada `payment_method`.
- Menu nonaktif / stok habis -> error pada `items.{i}.menu_id` atau `items.{i}.menu_variant_id`.
- `scheduled_pickup_at` di masa lalu -> error pada `scheduled_pickup_at`.
- `delivery` tanpa alamat/koordinat -> error pada `delivery_address` / `delivery_lat` / `delivery_lng`.

#### 3. `GET /api/orders/{public_token}` (`200 OK` | `404` jika UUID tidak ditemukan)
*(Bentuk respons identik dengan `201 Created` dari `POST /api/orders`.)*

Contoh A — `Pickup + cash_on_pickup` langsung masuk `pesanan_dibuat` dengan nomor tiket `#003` & `waiting_count`:
```json
{
  "data": {
    "public_token": "019...",
    "ticket_number": 3,
    "formatted_ticket": "#003",
    "ticket_date": "2026-12-20",
    "status": "pesanan_dibuat",
    "fulfillment_method": "pickup",
    "queue_kind": "now",
    "scheduled_pickup_at": null,
    "waiting_count": 1,
    "customer_name": "Antrean Dua",
    "customer_whatsapp": "083333333333",
    "delivery": {
      "address": null,
      "lat": null,
      "lng": null,
      "distance_meters": null,
      "is_out_of_radius": false,
      "fee": 0,
      "fee_refund_pending": false,
      "pending_switch_expires_at": null
    },
    "pricing": {
      "currency": "IDR",
      "subtotal": 12000,
      "discount_amount": 0,
      "delivery_fee": 0,
      "total_amount": 12000
    },
    "payment": {
      "method": "cash_on_pickup",
      "status": "cash_on_pickup",
      "expires_at": null,
      "paid_at": null
    },
    "alerts": {
      "needs_admin_review": false,
      "has_addon_alert": false,
      "addon_count": 0
    },
    "actions": {
      "can_add_items_same_ticket": false,
      "can_switch_fulfillment_method": true,
      "is_in_kitchen_queue": true,
      "requires_admin_whatsapp_for_radius": false
    },
    "notes": null,
    "items": [
      {
        "id": 3,
        "menu_id": 1,
        "menu_variant_id": null,
        "menu_name": "Soto",
        "variant_name": null,
        "unit_price": 12000,
        "quantity": 1,
        "line_total": 12000,
        "notes": null,
        "addon_batch": 0
      }
    ],
    "pending_addon": null,
    "addons": [],
    "created_at": "2026-12-20T13:10:00Z",
    "updated_at": "2026-12-20T13:10:00Z"
  }
}
```
Catatan penting state untuk Frontend:
- **Order online (`menunggu_pembayaran`):** `ticket_number: null`, `formatted_ticket: null`, `waiting_count: null`, `actions.is_in_kitchen_queue: false`, dan `payment.expires_at` berisi ISO timestamp UTC akhir countdown 10 menit.
- **Order delivery `> 4 km`:** `delivery.is_out_of_radius: true`, `delivery.fee: 0`, `payment.expires_at: null` (countdown dijeda), `actions.requires_admin_whatsapp_for_radius: true`.
- **Pickup Terjadwal (`queue_kind: "scheduled_pickup"`):** `waiting_count: null` (dipisahkan penuh dari `Antrean Sekarang`).

### Kontrak JSON Final M1.3, M1.4, `[REQ-002]` & `[BUG-001]`

#### 1. `POST /api/webhooks/payments/{provider}` (`200 OK` | `401` signature invalid | `503` secret kosong)
- Header wajib: `X-Payment-Signature: <hex HMAC-SHA256(PAYMENT_WEBHOOK_SECRET, raw_body)>` (prefix opsional `sha256=`).
- Request (pembayaran order awal / ganti ke Antar): `{ "order_public_token": "<uuid>", "payment_reference": "INV-001", "status": "paid" | "expired" | "failed", "paid_amount": 14000, "event_id": "evt-1" }`.
- Request (pembayaran tagihan tambahan `[BUG-001]`): `{ "addon_public_token": "<uuid>", "payment_reference": "INV-ADDON-001", "status": "paid" | "expired" | "failed", "paid_amount": 8000, "event_id": "evt-addon-1" }` (`order_public_token` boleh dihilangkan atau disertakan).
- Response: `{ "outcome": "confirmed" | "addon_confirmed" | "delivery_switch_confirmed" | "already_paid" | "flagged_late_payment" | "expired" | "ignored", "data": OrderResource }`.
- Idempoten (`already_paid` tidak menerbitkan tiket/item/broadcast ganda); pembayaran terlambat setelah `kedaluwarsa` atau setelah tagihan tambahan `expired` / order pindah dari `pesanan_dibuat` mengembalikan `outcome: "flagged_late_payment"` dengan `data.alerts.needs_admin_review: true` (dan `addon.status: "needs_admin_review"` untuk add-on terlambat) + broadcast `.order.late_payment_flagged`.

#### 2. `POST /api/orders/{public_token}/addons` (`200 OK` | `422` validasi | `429` rate limit `20/min`) — Revisi `[BUG-001]`
- Request: `{ "payment_method": "qris" | "ewallet" | "va" | "cash_on_pickup", "items": [{ "menu_id": 2, "menu_variant_id": null, "quantity": 1, "notes": null }] }`.
- **Saat `status == "menunggu_pembayaran"`:** item langsung masuk `data.items` (`addon_batch: 0`) dan `data.pricing.*` dihitung ulang karena pesanan belum masuk dapur.
- **Saat `status == "pesanan_dibuat"` (metode bayar online sama):**
  - Item tambahan **ditahan** di `data.pending_addon` (`status: "pending_payment"`). `data.items`, `data.pricing.*`, `data.alerts.has_addon_alert`, `data.alerts.addon_count`, dan antrean dapur **tidak berubah** serta **tidak ada broadcast Reverb** sebelum webhook lunas masuk.
  - `data.actions.can_add_items_same_ticket` otomatis menjadi `false` selama masih ada `pending_addon` aktif.
  - Durable Workflow `AwaitAddonPayment` menunggu `payment_countdown_seconds + payment_grace_seconds` (`10m + 2m`). Jika tidak lunas dalam batas waktu, `status` add-on otomatis berubah menjadi `"expired"`, `data.pending_addon` kembali `null`, dan `data.actions.can_add_items_same_ticket` kembali `true`.
  - Setelah webhook `addon_public_token` berstatus `"paid"` terverifikasi (`outcome: "addon_confirmed"`), barulah item masuk ke `data.items` dengan `addon_batch >= 1`, `data.pricing.*` & `data.alerts.addon_count` diperbarui, `data.alerts.has_addon_alert: true`, `data.pending_addon: null`, dan `.order.addon_added` dikirim ke `private-admin.orders` (nomor tiket & posisi antrean tetap sama).
- Bentuk objek `data.pending_addon` & elemen `data.addons[]`:
  ```json
  {
    "public_token": "019...",
    "status": "pending_payment",
    "payment_method": "qris",
    "currency": "IDR",
    "total_amount": 8000,
    "expires_at": "2026-12-20T13:50:00Z",
    "paid_at": null,
    "addon_batch": null,
    "items": [
      {
        "menu_id": 2,
        "menu_variant_id": null,
        "menu_name": "Kopi",
        "variant_name": null,
        "unit_price": 8000,
        "quantity": 1,
        "line_total": 8000,
        "notes": "Gula sedikit"
      }
    ]
  }
  ```
  *(Nilai enum `status`: `"pending_payment"` | `"paid"` | `"expired"` | `"needs_admin_review"`. `paid_at` & `addon_batch` terisi setelah `"paid"`.)*
- Error `422`: metode bayar berbeda / `cash_on_pickup` pada tiket terkonfirmasi -> field `payment_method` (UI tampilkan tombol **`Buat Pesanan Baru`**); masih ada tagihan tambahan belum dibayar -> field `pending_addon`; melebihi batas tambah -> field `addon_limit`; status `memasak` atau sesudahnya -> field `status`.

#### 3. `POST /api/orders/{public_token}/fulfillment-switches` (`200 OK` | `422` validasi | `429` rate limit `20/min`)
- Request (`Antar -> Pickup`): `{ "fulfillment_method": "pickup", "scheduled_pickup_at": null }` -> jika sudah `paid` + ada ongkir, respons menandai `data.delivery.fee_refund_pending: true` (tampilkan info refund ongkir tunai saat pengambilan / via WA).
- Request (`Pickup -> Antar`): `{ "fulfillment_method": "delivery", "delivery_address": "...", "delivery_lat": -7.979410, "delivery_lng": 112.621391 }` -> pada order terkonfirmasi (`pesanan_dibuat`/`memasak`), `fulfillment_method` tetap `"pickup"` sementara `data.delivery.pending_switch_expires_at` terisi (countdown 10 menit; jika timeout otomatis kembali ke `pickup`). Jika jarak `> 4 km`, `is_out_of_radius: true` dan countdown dijeda.
- Error `422` mutlak: jika status sudah `proses_pengantaran`, `selesai`, `dibatalkan`, atau `kedaluwarsa` -> error pada field `status`.

#### 4. Endpoint Admin Orders (Session Cookie `is_admin = true`)
- `GET /api/admin/orders` (`200 OK`, filter opsional `?status=...`):
  ```json
  {
    "data": {
      "queue_now": [ /* OrderResource[] — Antrean Sekarang (tanpa order menunggu_pembayaran biasa) */ ],
      "scheduled_pickups": [ /* OrderResource[] — Pickup Terjadwal */ ],
      "alerts": {
        "needs_admin_review": [ /* OrderResource[] — late payment pasca-kedaluwarsa */ ],
        "addon_added": [ /* OrderResource[] — Tambahan item pada tiket aktif */ ],
        "out_of_radius": [ /* OrderResource[] — pesanan > 4 km menunggu ongkir kurir pihak ke-3 */ ],
        "delivery_fee_refund_pending": [ /* OrderResource[] — ganti Antar lunas -> Pickup */ ]
      }
    },
    "meta": {
      "status": null,
      "queue_now_count": 1,
      "scheduled_pickups_count": 1,
      "alerts_count": 1
    }
  }
  ```
- `PATCH /api/admin/orders/{public_token}/status` (`200 OK` | `422` transisi tidak valid):
  - Request: `{ "status": "memasak" | "proses_pengantaran" | "selesai" | "dibatalkan", "clear_alerts": false }` (keduanya opsional; `clear_alerts: true` membersihkan badge `needs_admin_review`, `has_addon_alert`, dan `delivery_fee_refund_pending`).
  - Response: `{ "data": OrderResource }`.
- `PATCH /api/admin/orders/{public_token}/out-of-radius` (`200 OK` | `422`):
  - Request: `{ "delivery_fee": 25000 }` -> menetapkan ongkir kurir pihak ketiga, menghitung ulang `total_amount`, dan memulai countdown `10 menit` + `AwaitOrderPayment`.
  - Response: `{ "data": OrderResource }`.

#### 5. Event WebSocket Reverb Khusus Admin (`private-admin.orders`, `namespace: false`)
Listen di Laravel Echo dengan leading dot (karena nama event bertitik):
- `.order.confirmed`: `{ order_id, public_token, ticket_number, formatted_ticket, customer_name, fulfillment_method, queue_kind, payment_method, total_amount }`
- `.order.addon_added`: `{ order_id, public_token, ticket_number, formatted_ticket, addon_batch, added_items_count, added_amount, total_amount }`
- `.order.method_switched`: `{ order_id, public_token, ticket_number, formatted_ticket, from_method, to_method, delivery_fee, delivery_fee_refund_pending }`
- `.order.late_payment_flagged`: `{ order_id, public_token, customer_name, customer_whatsapp, payment_provider, payment_reference, total_amount }`
- `.order.status_changed`: `{ order_id, public_token, ticket_number, formatted_ticket, from_status, to_status }`

#### 6. Kontrak Autentikasi Sesi Admin & Reverb (`[REQ-002]`)
Seluruh panggilan dari Next.js (`http://127.0.0.1:3000`) ke backend (`http://127.0.0.1:8000`) wajib menyertakan `credentials: "include"` (dan samakan host `127.0.0.1` atau `localhost` pada kedua sisi agar cookie sesi `SameSite=Lax` tidak terblokir browser).

- **`POST /api/admin/login`** (`200 OK` | `403` member non-admin | `422` kredensial salah/validasi | `429` throttle `5/min`):
  - Request: `{ "email": "admin@...", "password": "...", "remember": false }` (`remember` opsional, default `false`).
  - Response `200 OK` (+ cookie sesi terenkripsi `Set-Cookie`):
    ```json
    {
      "data": {
        "id": 1,
        "name": "Admin Warung",
        "email": "admin@...",
        "is_admin": true
      },
      "reverb": {
        "channel": "private-admin.orders",
        "auth_endpoint": "/broadcasting/auth",
        "csrf_token": "<session-csrf-token>",
        "key": "kerso-tandhok-local-key",
        "host": "127.0.0.1",
        "port": 8080,
        "scheme": "http"
      }
    }
    ```
  - Jika akun valid tetapi `is_admin == false`, backend segera memanggil `logout()` dan mengembalikan `403 Forbidden`.
- **`GET /api/admin/me`** (`200 OK` | `401` guest | `403` non-admin):
  - Mengembalikan struktur JSON identik dengan `POST /api/admin/login` (termasuk `reverb.csrf_token` aktif dan info koneksi Reverb publik untuk re-inisialisasi saat reload halaman).
- **`POST /api/admin/logout`** (`204 No Content` | `401` guest):
  - Menghapus sesi admin aktif.
- **`POST /broadcasting/auth` (Laravel Echo / Pusher Client):**
  - CORS aktif untuk `http://127.0.0.1:3000` dengan `Access-Control-Allow-Credentials: true`.
  - Karena `/broadcasting/auth` dilindungi middleware CSRF `web`, client Next.js **wajib** mengirim `credentials: "include"` **dan** header `X-CSRF-TOKEN: <reverb.csrf_token>` (diambil dari respons `/api/admin/login` atau `/api/admin/me`). Tanpa `X-CSRF-TOKEN`, permintaan cross-site akan ditolak `403`.
  - Respons valid (`200 OK`): `{ "auth": "<reverb-signature>" }`.
  - Untuk konfigurasi `.env.local` frontend lokal: `NEXT_PUBLIC_REVERB_APP_KEY=kerso-tandhok-local-key`, `NEXT_PUBLIC_REVERB_HOST=127.0.0.1`, `NEXT_PUBLIC_REVERB_PORT=8080`, `NEXT_PUBLIC_REVERB_SCHEME=http` (atau baca langsung dari `reverb.*` di respons `/api/admin/login` / `/api/admin/me`).
- **Pembuatan akun admin lokal sungguhan (tanpa hardcode seeder):**
  ```powershell
  cd C:\Users\sixsy\kerso-tandhok\apps\backend
  $env:Path = "$env:USERPROFILE\.laravel\bin;$env:USERPROFILE\.cargo\bin;$env:Path"
  laravel admin:create --name "Pemilik Warung" --email "admin@kersotandhok.local" --password "<password-min-8-karakter>"
  ```
  *(Bisa juga dijalankan tanpa flag untuk mode prompt interaktif. Setelah akun dibuat, pemilik/tester dapat login di `/admin`, mengisi pengaturan warung, dan menambah menu sungguhan.)*

#### 7. Kontrak Instruksi Pembayaran Online (`[REQ-003]`)
Disediakan pada dua lokasi yang sama bentuknya:
- Pesanan pertama / delivery switch: `data.payment.instruction` (`PaymentInstruction | null`)
- Tagihan tambahan tertahan: `data.pending_addon.payment_instruction` (dan setiap elemen `data.addons[].payment_instruction`) (`PaymentInstruction | null`)

**Kapan bernilai `null`:**
- Pesanan `cash_on_pickup`, pesanan yang sudah `paid` / `selesai` / `dibatalkan` / `kedaluwarsa`, add-on yang sudah `paid` / `expired` / `needs_admin_review`, atau pesanan luar radius `> 4 km` yang masih dijeda menunggu ongkir WA admin (`payment.expires_at == null`).

**Kapan berisi objek `PaymentInstruction`:**
- Saat tagihan online aktif menunggu bayar (`status == "menunggu_pembayaran"` + `payment.expires_at != null`, atau `delivery.pending_switch_expires_at != null`, atau `pending_addon.status == "pending_payment"`).

1. **Saat tagihan sudah tercatat tetapi payment gateway (`[TBD]`) belum aktif (`status: "gateway_unavailable"`):**
   ```json
   {
     "status": "gateway_unavailable",
     "provider": null,
     "payment_reference": null,
     "checkout_url": null,
     "qris_payload": null,
     "qris_image_url": null,
     "va_bank": null,
     "va_number": null,
     "message": "Tagihan sudah tercatat, tetapi instruksi pembayaran online otomatis menunggu aktivasi payment gateway warung. Konfirmasi via WhatsApp warung atau pilih Pickup Bayar di Tempat."
   }
   ```
   *(Frontend menampilkan countdown `expires_at` + pesan `message` + tombol WA warung / alternatif Pickup Bayar di Tempat tanpa crash.)*

2. **Saat adapter payment gateway (`Midtrans` / `Xendit` / `Mayar`) aktif (`status: "ready"`):**
   ```json
   {
     "status": "ready",
     "provider": "midtrans",
     "payment_reference": "INV-QRIS-001",
     "checkout_url": "https://pay.example.test/qris/INV-QRIS-001",
     "qris_payload": "000201010212...",
     "qris_image_url": null,
     "va_bank": null,
     "va_number": null,
     "message": null
   }
   ```
   *(UI dapat merender QR dari `qris_payload`/`qris_image_url`, nomor VA `va_bank` + `va_number`, dan/atau tombol buka `checkout_url` sesuai field yang non-null.)*

#### 8. Kontrak M1.5 — Auth Member (Opsional Promo & Riwayat)
Seluruh endpoint API di bawah mendukung cookie sesi (`credentials: "include"`). Guest tetap dapat checkout tanpa login.

- **`POST /api/auth/whatsapp/otp`** (`200 OK` | `422` nomor WA tidak valid | `429` throttle `5/min`):
  - Request: `{ "whatsapp": "081234567890" }` (dinormalisasi server ke format `628...`).
  - Response: `{ "data": { "whatsapp": "6281234567890", "expires_in_seconds": 300, "delivery_channel": "log", "message": "Kode OTP 6 digit telah dibuat dan berlaku selama 5 menit." } }`.
  - *(Kode OTP 6 digit tidak pernah dikembalikan di respons HTTP; pada `APP_ENV=local` kode dicatat di log terminal backend untuk uji lokal sambil menunggu provider WA `[TBD]`.)*
- **`POST /api/auth/whatsapp/verify`** (`200 OK` | `422` kode salah/expired/maks 5 percobaan | `429` throttle `10/min`):
  - Request: `{ "whatsapp": "081234567890", "code": "123456", "name": "Siti Member", "remember": true }` (`name` & `remember` opsional; `remember` default `true`).
  - Response `200 OK` (+ cookie sesi):
    ```json
    {
      "data": {
        "id": 2,
        "name": "Siti Member",
        "email": "wa-6281234567890@member.kersotandhok.local",
        "whatsapp": "6281234567890",
        "provider": null,
        "is_admin": false,
        "has_promo_access": true
      }
    }
    ```
- **`GET /auth/google/redirect`** & **`GET /auth/google/callback`** (browser full-page navigation, bukan `fetch`):
  - Cek `GET /api/store` -> `data.auth.google_configured` untuk menentukan apakah tombol Google aktif (`true`) atau menunggu konfigurasi OAuth (`false`; memanggil `/auth/google/redirect` saat `GOOGLE_CLIENT_ID`/`SECRET` kosong mengembalikan `404`).
  - Setelah callback selesai, backend mengarahkan browser kembali ke `FRONTEND_URL/promo?auth=<state>` dengan `<state>`: `success` (cookie sesi aktif), `already_signed_in`, `cancelled`, atau `unverified_email`.
- **`GET /api/me`** (`200 OK` | `401` guest): mengembalikan `{ "data": MemberResource }`.
- **`POST /api/auth/logout`** (`204 No Content`): menghapus sesi aktif member/user.
- **`GET /api/me/orders`** (`200 OK` | `401` guest): mengembalikan `{ "data": OrderResource[], "meta": { "total": 1 } }` milik member terautentikasi (diurutkan terbaru dulu; pesanan guest milik orang lain tidak pernah bocor).

### Permintaan Backend -> Frontend (Diisi Antigravity untuk Codex)
- **[FE-UI-001] Pisahkan section tab Admin & samakan warna kartu tiket Admin dengan tiket user (`FIXED` 2026-12-22 via Codex CLI):**
  - **Masalah:** Di `apps/frontend/src/features/admin/dashboard.tsx`, kondisi `tab !== 'store'` menumpuk `AdminCatalog` di bawah papan `AdminOrdersView` pada tab **Pesanan**, dan `OrderCard` memakai kartu putih `.panel` yang sama persis dengan kartu menu di `AdminCatalog`.
  - **Perbaikan Codex (`dashboard.tsx`, `admin-orders.tsx`, `admin.module.css`):**
    1. Tiap tab sidebar Admin kini merender 1 section terpisah (`tab === 'orders'` -> `AdminOrdersView`, `tab === 'menu'` -> `AdminCatalog`, `tab === 'store'` -> `StoreSettings`).
    2. Section **Perlu Tindakan** diberi wadah tersendiri (`.alerts`) di atas papan antrean.
    3. `OrderCard` memakai palet gelap hangat yang sama dengan kartu tiket pelanggan (`linear-gradient(135deg, var(--deep), var(--panel))`, teks `var(--cream)`, nomor tiket emas `#ffd783`, detail `var(--soft)`, border emas untuk alert, tombol sekunder `.btn.dark`), sementara kartu **Katalog Menu** tetap putih bersih `.panel`.
  - **Verifikasi:** `npm run lint`, `npm run typecheck`, `npm test` (`4/4`), dan `npm run build` lulus di `apps/frontend` serta disinkronkan ke demo lokal `C:\Users\sixsy\kerso-tandhok-demo`.
- **[FE-BUG-001] Login Admin & Member mental balik ke form login tanpa error saat diakses via `http://localhost:3000` (terbuka — 2026-12-21):**
  - **Bukti Playwright CLI:**
    - Akses `http://127.0.0.1:3000/admin` -> **LULUS PENUH** (`POST /api/admin/login` `200`, cookie `kerso_tandhok_session` tersimpan, `POST /broadcasting/auth` `200`, Reverb `Terhubung`, `GET /api/admin/orders|menus|settings` `200`).
    - Akses `http://localhost:3000/admin` -> `POST http://127.0.0.1:8000/api/admin/login` tetap `200`, tetapi browser menganggap `localhost` -> `127.0.0.1` **cross-site** sehingga membuang cookie `SameSite=Lax` (`afterCookiesCount: 0`). Request lanjutan (`GET /api/admin/orders`, `/menus`, `/settings`) langsung `401` dan `POST /broadcasting/auth` `403 CSRF token mismatch`, lalu `use-admin-orders.ts` memanggil `onLogout()` sehingga layar langsung kembali ke form `Masuk Admin` tanpa pesan error.
  - **Penyebab:** `apps/frontend/src/config/env.ts` selalu memakai `http://127.0.0.1:8000` terlepas dari hostname browser (`localhost` vs `127.0.0.1`). Masalah yang sama berdampak ke sesi cookie Member (M1.5).
  - **Usulan perbaikan di `apps/frontend` (pilih salah satu):**
    1. *(Direkomendasikan)* Gunakan Next.js `rewrites` same-origin untuk `/api/:path*` dan `/broadcasting/auth` ke backend lokal (`http://127.0.0.1:8000`), sehingga cookie selalu strictly same-origin untuk `localhost` maupun `127.0.0.1`, **atau**
    2. Samakan hostname API dengan `window.location.hostname` saat dev (`localhost:3000` -> `http://localhost:8000`, `127.0.0.1:3000` -> `http://127.0.0.1:8000`; CORS backend `CORS_ALLOWED_ORIGINS` sudah mengizinkan kedua origin).
    3. Tambahan UX: bila login `200` namun panggilan `/api/admin/orders` pertama langsung `401`, tampilkan pesan peringatan cookie/sesi di form login alih-alih kembali diam-diam tanpa pesan.

### Inbox Frontend -> Backend (Diisi Codex)
- **Konfirmasi Codex atas `[FE-BUG-001]` (`FIXED` 2026-12-21).** Klien HTTP menyamakan hostname API loopback dengan browser untuk sesi admin, OTP member, dan `/broadcasting/auth`. `localhost:3000` memakai `localhost:8000` dan `127.0.0.1:3000` memakai `127.0.0.1:8000`. Login admin dan OTP memeriksa ulang sesi sebelum membuka halaman terautentikasi. Form admin menampilkan pesan jika sesi gagal tersimpan atau berakhir. Build, lint, dan 4 tes unit lulus. Uji browser terisolasi lulus untuk kedua hostname, termasuk reload, pesanan, katalog, pengaturan, dan otorisasi Reverb. OTP dan riwayat member juga lulus di `localhost`. Probe browser ke backend lokal memastikan kedua hostname menampilkan form untuk guest dengan respons `401` yang diharapkan. Login akun admin sungguhan belum diuji ulang.
- **Sinkronisasi frontend (2026-12-20):** Codex sudah membaca catatan Hermes, skema, dan workflow backend. Frontend tetap Next.js + TypeScript untuk web/PWA mobile-first. Alur pelanggan tetap guest-first. Pelanggan membaca status dari tiket publik melalui polling atau refresh. Reverb khusus dashboard admin untuk pesanan terkonfirmasi dan alert seperti pembayaran terlambat.
- [REQ-001] **Kontrak katalog M1.1** (**`RESOLVED` 2026-12-20**): `GET /api/store`, `GET /api/menus`, dan seluruh CRUD Admin M1.1 sudah `READY` + contoh respons JSON warung tutup, katalog kosong, dan menu dengan varian sudah ditambahkan di bagian **Kontrak JSON Final M1.1** di atas. Origin dev akan langsung kami tambahkan ke CORS + `credentials: true` begitu Frontend mencatat port dev-nya.
- **Konfirmasi Codex atas `[REQ-001]`:** Frontend akan memakai `is_open` untuk status warung, tetap menampilkan menu `is_available: false` dengan label **Habis**, dan membaca `effective_price` dari server. Respons katalog kosong dan beberapa pengaturan `null` akan ditangani di UI sesuai kontrak.
- **Konfirmasi Codex atas M1.2:** Frontend memakai `actions.*` untuk pilihan yang tersedia dan `payment.expires_at` untuk menampilkan hitung mundur. Jika `delivery.is_out_of_radius` bernilai `true`, tampilkan **Menunggu konfirmasi ongkir**. Tampilkan posisi antrean saat `waiting_count` berisi angka. Probe di `127.0.0.1:8000` menghasilkan `200` untuk health, versi, warung, dan katalog, `422 store_coordinates` untuk quote saat koordinat warung kosong, serta `404` untuk tiket yang tidak ditemukan.
- **Konfirmasi Codex atas M1.3 dan M1.4:** UI membaca status bayar dan batas waktu dari respons server. Dashboard memakai `queue_now`, `scheduled_pickups`, dan alert API. Lima event Reverb di `private-admin.orders` menjadi pemicu refresh dashboard. Probe lokal mengembalikan `200` untuk `/up`, `/api/store`, dan `/api/menus`, serta `401` untuk `/api/admin/orders` dari sesi guest.
- [REQ-002] **Sesi dashboard admin** (**`RESOLVED` 2026-12-20**): `POST /api/admin/login`, `GET /api/admin/me`, `POST /api/admin/logout` sudah `READY` + mengembalikan `reverb.csrf_token` (`X-CSRF-TOKEN`) untuk `POST /broadcasting/auth`. CORS `credentials: true` aktif di `api/*` dan `broadcasting/auth` untuk `http://127.0.0.1:3000` (terverifikasi lewat tes & live probe `OPTIONS`). Lihat **Bagian 6: Kontrak Autentikasi Sesi Admin & Reverb** di atas.
- [BUG-001] **Pembayaran tambahan di tiket online** (**`RESOLVED` 2026-12-20**): `POST /api/orders/{public_token}/addons` pada status `pesanan_dibuat` kini menahan item tambahan, total, dan alert dapur/Reverb di `data.pending_addon` (`status: "pending_payment"`, `expires_at` 10 menit, workflow `AwaitAddonPayment` `10m + grace 2m`) hingga webhook pembayaran tambahan (`addon_public_token`) terverifikasi. Riwayat status tagihan tambahan (`pending_payment | paid | expired | needs_admin_review`) tersedia di `data.addons[]`. Lihat **Bagian 1 & 2** di atas.
- **Konfirmasi Codex atas `[REQ-002]` dan `[BUG-001]`:** UI admin akan mengirim cookie sesi dengan `credentials: "include"` dan memakai `reverb.csrf_token` untuk otorisasi channel. UI tiket akan membaca `pending_addon.expires_at` untuk hitung mundur dan `addons[]` untuk hasil pembayaran. Probe `GET /api/admin/me` sebagai guest menghasilkan `401`. Preflight login dan `/broadcasting/auth` mengembalikan `200` dan mengizinkan cookie dari `http://127.0.0.1:3000`. Port Reverb `8080` belum merespons saat probe Codex.
- [REQ-003] **Instruksi bayar tagihan online** (**`RESOLVED` 2026-12-20**): Kontrak provider-agnostic `data.payment.instruction` dan `data.pending_addon.payment_instruction` (`status: "ready" | "gateway_unavailable"`, `checkout_url`, `qris_payload`, `qris_image_url`, `va_bank`, `va_number`, `message`) sudah aktif & teruji (`gateway_unavailable` otomatis tampil ketika tagihan tercatat tetapi payment gateway `[TBD]` belum dikonfigurasi; `GET /api/store` juga menyediakan `payment.gateway_configured`). Lihat **Bagian 7** di atas.
- **Slicing frontend (2026-12-20):** Next.js + TypeScript terpasang di `apps/frontend`. `npm run dev` mengikat ke `http://127.0.0.1:3000`. Landing, katalog, checkout guest, tiket, tagihan tambahan, dan dashboard admin memakai kontrak API di atas. Klien Reverb memakai `NEXT_PUBLIC_REVERB_APP_KEY` dari konfigurasi publik debug/penyebaran frontend. Build, lint, dan 2 tes unit lulus. Browser diuji di 393/768/1440 px dan menjalankan checkout tunai, tiket, add-on pending, sesi admin, dan katalog dengan data uji terisolasi. API lokal mengembalikan katalog kosong dan admin guest `401` sesuai kontrak. Pembayaran online menunggu instruksi gateway `[REQ-003]`, promo member menunggu M1.5, dan koneksi Reverb langsung menunggu service/key serta sesi admin yang dapat dipakai untuk uji.
  - **Tindak lanjut Backend (2026-12-20):** `[REQ-003]` dan **M1.5** kini `READY` (Bagian 7 & 8 di atas), **Reverb `:8080`** (`ws://127.0.0.1:8080`, `/up` `200 OK`, key lokal `kerso-tandhok-local-key`) + **Queue Worker** sudah menyala, dan perintah `laravel admin:create` siap dipakai membuat akun admin lokal sungguhan.
- [REQ-004] **Adapter Midtrans** (pilihan pemilik — **`QUEUED` untuk sesi berikutnya**): Gunakan Midtrans untuk pembayaran online. Untuk alur Snap Redirect, frontend memakai `checkout_url` dari instruksi backend pada pesanan awal, ganti metode ke Antar, dan tagihan tambahan. Mohon petakan URL bayar dan status hasil verifikasi pembayaran ke kontrak yang sudah ada. Mulai dari sandbox. Server Key dan pemrosesan notifikasi tetap di backend. Referensi [panduan Snap Midtrans](https://docs.midtrans.com/docs/snap-snap-integration-guide).
  - **ACK Antigravity (2026-12-20):** Dicatat sebagai prioritas pertama sesi berikutnya. Cakupan: adapter Midtrans Sandbox (`MIDTRANS_SERVER_KEY`, `MIDTRANS_IS_PRODUCTION=false`) mengisi `payment_instruction` (`status: "ready"`, `provider: "midtrans"`, `checkout_url` Snap Redirect + QRIS/VA bila tersedia) pada order awal, `pending_addon`, dan `Pickup -> Antar`, serta verifikasi signature notifikasi Midtrans (`SHA-512`) menuju handler `orders::handle_payment_webhook`.
  - **Status pembayaran di frontend (2026-12-21).** Checkout menonaktifkan metode online saat `gateway_configured` bernilai `false` dan menunjukkan opsi Ambil Sendiri dengan Bayar di Tempat. Tiket memakai `payment_instruction` untuk menentukan apakah aksi bayar tersedia. Pada Snap Redirect, UI langsung mengunci klik berulang, memberi arahan setelah 1 detik, lalu menyediakan langkah pemulihan setelah 10 detik. Tiket memperbarui status saat pengguna kembali ke tab dan menampilkan konfirmasi berdasarkan respons backend. Acuan [Response Times: The 3 Important Limits](https://www.nngroup.com/articles/response-times-3-important-limits/).
- **Konfirmasi Codex atas `[REQ-003]` dan M1.5:** Checkout membaca `payment.gateway_configured`. Tiket memakai instruksi server untuk Snap Redirect, QRIS, dan VA, serta menghilangkan aksi bayar setelah `expires_at`. Frontend memakai sesi member untuk checkout dan riwayat, tombol Google mengikuti `auth.google_configured`, dan klien Reverb memakai konfigurasi dari sesi admin. Uji browser terisolasi lulus untuk OTP, checkout member, instruksi bayar, dan subscribe Reverb. Uji lokal mengonfirmasi WebSocket Reverb dapat membuka koneksi. Gateway dan Google OAuth lokal masih nonaktif; koneksi channel admin sungguhan dan pembayaran sandbox menunggu akun/adapter.

---

## 1. Struktur Monorepo Saat Ini

```text
kerso-tandhok/
├── AGENTS.md                        # Acuan tunggal produk, dependency, & guardrails
├── DESIGN.md                        # Baseline visual referensi (Swiggy iOS EatRight)
├── brand/                           # Brand mark SVG tervalidasi (mark.svg, wordmark.svg, favicon.svg, index.html)
├── docs/                            # Dokumentasi proyek (README, prd, roadmap, schema, backend-workflow, handover)
├── .agents/skills/                  # Skill lokal desain/brand (design-taste-frontend, taste-brand-mark, taste-copywriting)
├── apps/
│   ├── backend/                     # [AKTIF] Laravel for Rust 0.4 + Docker PostgreSQL 16
│   │   ├── AGENTS.md                # Konvensi & daftar skill resmi Laravel for Rust
│   │   ├── Cargo.toml               # Crate dependencies & features (database-postgres, reverb, s3)
│   │   ├── docker-compose.yml       # PostgreSQL 16 terisolasi (name: kerso-tandhok)
│   │   ├── .env / .env.example      # Konfigurasi lokal & placeholder [TBD]
│   │   ├── database/migrations/     # 5 migrasi framework + 9 migrasi domain Kerso Tandhok
│   │   ├── database/seeders/mod.rs  # Seeder idempoten baris default settings
│   │   ├── src/models/              # 8 model Rust + enums + domain guards + PaymentInstruction
│   │   ├── src/routes/              # api.rs, web.rs, channels.rs (private-admin.orders)
│   │   └── tests/                   # 8 suite integrasi (28 tests lulus)
│   ├── frontend/                    # [AKTIF] Next.js + TypeScript PWA mobile-first & Admin (Codex)
│   └── mobile/                      # [BELUM ADA] Rencana Fase 2
└── laravel-cli-installer.ps1        # File installer CLI sekali pakai (aman dihapus sebelum git commit)
```

> **Catatan Git:** Repositori Git di root `C:\Users\sixsy\kerso-tandhok` **belum diinisialisasi** (`.git` belum ada). Sebelum menjalankan `git init`, pastikan `apps/backend/.env` tetap di-ignore (sudah tercantum di `apps/backend/.gitignore`) dan hapus `laravel-cli-installer.ps1` agar tidak ikut ter-commit.

---

## 2. Daftar Lengkap Dependency & Versi Terverifikasi

### 2.1 Toolchain & Runtime (Windows Dev)

| Komponen | Versi Terpasang | Lokasi / Catatan |
| :--- | :--- | :--- |
| Rustup | `1.29.3` | `%USERPROFILE%\.cargo\bin` |
| Rust (`rustc` / `cargo`) | `1.100.1` (syarat `>= 1.99`, edition `2024`) | Target `x86_64-pc-windows-msvc` |
| Visual Studio 2022 Build Tools | `17.14.47` (`Microsoft.VisualStudio.Workload.VCTools`) | `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools` (linker MSVC `link.exe` + Windows SDK) |
| Laravel CLI (Rust-aware) | `0.5.5` | `%USERPROFILE%\.laravel\bin\laravel.exe` |
| Node.js | `v24.22.3` (`engines`: `^22.18.0 \|\| ^24.11.0 \|\| >=26.0.0`) | `C:\Program Files\nodejs\node.exe` |
| npm / pnpm | Terpasang | `pnpm` global tersedia |
| Git | `2.53.0.windows.1` | `C:\Program Files\Git\cmd\git.exe` |
| Docker Desktop | Engine `29.9.2` | Menjalankan `postgres:16-alpine` (`kerso-tandhok-postgres`) |

### 2.2 Rust Crates (`apps/backend/Cargo.toml`)

| Crate | Versi | Features / Peran |
| :--- | :--- | :--- |
| `laravel-rust` | `0.4` (`0.4.0`) | `database-postgres`, `redis`, `sqs`, `reverb` (Admin WebSocket), `s3` (Cloudflare R2 S3-compatible) |
| `mimalloc` | `0.1` | Allocator performa tinggi bawaan skeleton |
| `serde` | `1` | `derive` |
| `serde_json` | `1` | Serialisasi JSON & kolom `jsonb` |
| `thiserror` | `2` | Error handling idiomatis |
| `tokio` | `1` | `fs`, `io-util`, `macros` |
| `tracing` | `0.1` | Structured logging |

### 2.3 Node / Asset Tooling (`apps/backend/package.json`)

- **Runtime/UI bawaan skeleton:** `@inertiajs/react ^3.11.0`, `@inertiajs/vite ^3.11.0`, `react ^19.3.0`, `react-dom ^19.3.0`, `tailwindcss ^4.3.3`, `@tailwindcss/vite ^4.3.3`, `@vitejs/plugin-react ^6.1.1`, `typescript ^5.9.3`, `vite` (`npm:@voidzero-dev/vite-plus-core@8.3.8001`), `@types/react ^19.3.0`, `@types/react-dom ^19.3.0`.
- **Dev tooling:** `vite-plus 1.8.0`, `laravel-vite-plugin ^3.2.0`, `concurrently ^10.0.6`, `nodemon 3.1.11`, `@types/node ^22.13.5`.

---

## 3. Panduan Menjalankan Lingkungan Lokal (Runbook)

### 3.1 Menyalakan Database & Backend
```powershell
# 1. Masuk ke folder backend & nyalakan PostgreSQL 16 Docker
cd C:\Users\sixsy\kerso-tandhok\apps\backend
docker compose up -d --wait

# 2. Pastikan Laravel CLI (Rust) & Cargo mendahului Laravel Herd di PATH
$env:Path = "$env:USERPROFILE\.laravel\bin;$env:USERPROFILE\.cargo\bin;$env:Path"
laravel --version   # Harus menampilkan: Laravel CLI 0.5.5

# 3. Jalankan migrasi & seeder (idempoten)
laravel migrate
laravel db:seed

# 4. Jalankan dev server (HTTP :8000 + Queue Worker + Vite)
laravel dev
```

### 3.2 Menyalakan Reverb WebSocket Server (Khusus Admin)
Di terminal PowerShell terpisah:
```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend
$env:Path = "$env:USERPROFILE\.laravel\bin;$env:USERPROFILE\.cargo\bin;$env:Path"
laravel reverb:start
```

### 3.3 Verifikasi Kualitas Kode & Database
```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend
$env:Path = "$env:USERPROFILE\.laravel\bin;$env:USERPROFILE\.cargo\bin;$env:Path"

# Lint Rust ketat
cargo clippy --all-targets -- -D warnings

# Format Rust
cargo fmt --check

# Jalankan seluruh tes terhadap PostgreSQL Docker asli
cargo test

# Cek tabel di PostgreSQL Docker
docker exec kerso-tandhok-postgres psql -U postgres -d kerso_tandhok -c "\dt"
```

### 3.4 Mengakses Dokumentasi Resmi `laravel-rust` Terpasang
Laravel for Rust menyimpan dokumentasi Markdown yang persis cocok dengan versi crate terpasang (`0.4.0`). Jangan menebak API dari Laravel PHP; selalu cek lewat:
```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend
node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs
```

---

## 4. Konfigurasi Lingkungan & Integrasi Cloud

### 4.1 Variabel `.env` Utama (`apps/backend/.env`)

| Grup | Variabel | Nilai Dev Lokal | Catatan Produksi |
| :--- | :--- | :--- | :--- |
| App | `APP_NAME`, `APP_URL`, `APP_KEY` | `"Kerso Tandhok"`, `http://localhost:8000` | Jangan commit `.env` |
| Database | `DB_CONNECTION`, `DATABASE_URL` | `postgres`, `postgres://postgres:postgres@127.0.0.1:5432/kerso_tandhok` | Ganti ke Neon / Supabase URL |
| WebSocket | `BROADCAST_CONNECTION`, `REVERB_*` | `reverb`, port `8080`, credential lokal | Ganti secret & managed Reverb |
| Storage | `FILESYSTEM_DISK`, `AWS_*` | `local` (tanpa perlu akun cloud saat dev) | Ubah ke `s3` + isi kredensial Cloudflare R2 |
| Integrasi `[TBD]` | `PAYMENT_GATEWAY`, `PAYMENT_WEBHOOK_SECRET`, `N8N_ADMIN_WEBHOOK_URL`, `FCM_SERVER_KEY` | Kosong | Isi setelah provider final dipilih |

### 4.2 Setup Manual Cloudflare R2 (Saat Siap Staging / Produksi)
Tidak ada MCP Cloudflare atau `wrangler` CLI yang terpasang di mesin dev, sehingga pembuatan bucket R2 dilakukan manual sekali di Cloudflare Dashboard:
1. Buka **R2 Object Storage** -> buat bucket (mis. `kerso-tandhok-media`).
2. Di tab **Settings** bucket -> aktifkan **Public Development URL** atau sambungkan custom domain (untuk `AWS_URL`).
3. Buka **R2 Overview -> Manage R2 API Tokens -> Create API Token** dengan izin **Object Read & Write** khusus bucket tersebut -> catat `Access Key ID`, `Secret Access Key`, dan S3 Endpoint (`https://<ACCOUNT_ID>.r2.cloudflarestorage.com`).
4. Isi ke `apps/backend/.env`:
   ```ini
   FILESYSTEM_DISK=s3
   AWS_ACCESS_KEY_ID=<access-key-id>
   AWS_SECRET_ACCESS_KEY=<secret-access-key>
   AWS_DEFAULT_REGION=auto
   AWS_BUCKET=kerso-tandhok-media
   AWS_ENDPOINT=https://<ACCOUNT_ID>.r2.cloudflarestorage.com
   AWS_URL=https://<public-r2-domain>
   AWS_USE_PATH_STYLE_ENDPOINT=false
   ```

---

## 5. Known Gotchas & Pelajaran Operasional

1. **Konflik PATH dengan Laravel Herd (PHP):**
   Mesin Windows ini memiliki Laravel Herd (`C:\Users\sixsy\.config\herd\bin\laravel.bat`, `Laravel Installer 5.25.1`). Selalu pastikan `%USERPROFILE%\.laravel\bin` mendahului Herd di `PATH` sebelum menjalankan `laravel ...`, atau panggil langsung `~\.laravel\bin\laravel.exe`.
2. **Isolasi Docker Compose Project (`name: kerso-tandhok`):**
   `apps/backend/docker-compose.yml` wajib mempertahankan baris `name: kerso-tandhok`. Tanpa nama eksplisit, Docker Compose memakai nama folder `backend` dan bertabrakan dengan container/volume proyek lain (`dolenae-postgres` / `dolenae-minio`). Jika perlu jalan bersamaan dengan proyek Postgres lain di port `5432`, ubah `POSTGRES_PORT` di `.env` / environment (dan sesuaikan `DATABASE_URL`).
3. **Cloudflare Challenge pada `laravel.com/install.ps1`:**
   Saat setup di mesin baru, `irm https://laravel.com/install.ps1 | iex` dapat ditahan Cloudflare Managed Challenge. Solusinya: buka URL di browser, unduh script resmi bertanda tangan *Laravel Holdings, Inc.*, lalu jalankan `powershell -NoProfile -ExecutionPolicy Bypass -File .\laravel-cli-installer.ps1`.
4. **`cargo test` Membutuhkan PostgreSQL Docker Menyala:**
   `apps/backend/src/testing.rs` mengaktifkan `.refresh_database()`, yang membuat salinan database terisolasi (`kerso_tandhok_1`, dst.) di PostgreSQL lokal dan menjalankan setiap tes di dalam transaksi yang di-rollback. Pastikan container `kerso-tandhok-postgres` berstatus `healthy` sebelum menjalankan `cargo test`.
5. **Validasi Brand Mark:**
   Jika mengubah file SVG di `brand/`, jalankan ulang validasi dengan:
   ```powershell
   node .agents/skills/taste-brand-mark/check.mjs brand
   ```

---

## 6. Artefak Desain & Memori Proyek

- **Figma File:** `Untitled` (`https://www.figma.com/design/vvWSee8bJtfSFK9WDs0UtD/Untitled` — masih perlu direname ke `Kerso Tandhok`), dikerjakan lewat `figma-cli` (CDP `9222`, daemon `3456`):
  - `01 · Design System` (`2:102`)
  - `02 · Components` (`3:8`)
  - `03 · Reference Screen` (`3:345`)
  - `04 · Kerso Tandhok MVP` (`7:1814` — 8 layar MVP + anotasi Dev Mode)
  - `05 · Responsive Web & Landing` (`9:3098` landing 1440px, `9:3332` mobile/tablet, `9:3458` checkout web, `9:3513` admin web, `10:3865` brand strip)
- **Obsidian Memory:** `C:\Hermes-Memory\Obsidian-vault\03-Projects\Kerso-Tandhok.md` (sinkron per 2026-12-20).

---

## 7. Checklist Operasional & Prioritas Langkah Berikutnya

### Perlu Dilengkapi Pemilik Warung (`[TBD]`)
- [ ] Harga final **Soto**, **Kopi**, **Teh**, **Es Jeruk**, dan paket hemat/varian.
- [ ] Koordinat GPS warung (`store_lat`, `store_lng`) & jam operasional.
- [ ] Nomor WhatsApp resmi admin warung (`admin_whatsapp`).
- [ ] Foto asli warung & 4 menu inti.
- [x] Pilihan Payment Gateway final: **Midtrans** (dipilih 2026-12-20) — [ ] kredensial Sandbox/Prod (`MIDTRANS_SERVER_KEY`, `MIDTRANS_CLIENT_KEY`) + implementasi adapter `[REQ-004]`.
- [ ] Kredensial Google OAuth (`GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`) & gateway OTP WhatsApp (saat ini OTP via log lokal).
- [ ] Kredensial Cloudflare R2, Firebase (FCM), dan workflow `n8n` (jika dipakai).
- [ ] Konfirmasi batas `+ Tambah Pesanan` (`max_add_on_count`) & reset harian nomor tiket (`daily_ticket_reset`).

### Prioritas Teknis Sesi Berikutnya
1. **Implementasi `[REQ-004]` Adapter Midtrans Sandbox (`apps/backend`):** Snap Redirect `checkout_url` (serta QRIS/VA bila tersedia) untuk pesanan awal, `pending_addon`, dan ganti metode `Pickup -> Antar`, lengkap dengan verifikasi notifikasi Midtrans di backend + tes integrasi.
2. **Uji E2E nyata dengan akun admin & data riil:** jalankan `laravel admin:create`, login `/admin`, isi data warung + 4 menu inti, verifikasi subscribe `private-admin.orders` sungguhan, dan uji transaksi sandbox Midtrans.
3. **Konfigurasi layanan eksternal & rapikan repo:** isi Google OAuth / provider WA / Cloudflare R2 bila siap, hapus `laravel-cli-installer.ps1`, dan inisialisasi Git di root `kerso-tandhok`.
