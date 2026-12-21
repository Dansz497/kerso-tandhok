# Arsitektur & Workflow Backend — Kerso Tandhok

- **Stack:** Laravel for Rust `0.4` (`apps/backend`) + PostgreSQL 16 + Reverb WebSocket + Queue Worker + Durable Workflows
- **Acuan Kode:** [apps/backend/src/app.rs](../apps/backend/src/app.rs), [apps/backend/src/models/](../apps/backend/src/models/), [apps/backend/src/routes/channels.rs](../apps/backend/src/routes/channels.rs)
- **Konvensi Implementasi:** [apps/backend/AGENTS.md](../apps/backend/AGENTS.md)

---

## 1. Status Implementasi Saat Ini vs Target

| Komponen Backend | Status | Lokasi / Catatan |
| :--- | :--- | :--- |
| Fondasi app, routing, health check (`/up`, `/api/version`) | **Sudah ada & teruji** | `src/app.rs`, `src/routes/api.rs`, `tests/api.rs` |
| 14 migrasi PostgreSQL + 8 model Rust + `PaymentInstruction` + guard domain (`Setting`, `Order`, `OrderAddon`) | **Sudah ada & teruji** | `database/migrations/`, `src/models/`, `tests/schema.rs` |
| Seeder baris default `settings` & CLI `admin:create` | **Sudah ada & teruji** | `database/seeders/mod.rs`, `src/console/admin.rs`, `tests/admin_auth.rs` |
| Sesi Admin (`login`, `me`, `logout`), Reverb CSRF & CORS `credentials: true` (`[REQ-002]`) | **Sudah ada & teruji** | `src/http/handlers/admin/sessions.rs`, `src/config/cors.rs`, `src/routes/channels.rs`, `tests/admin_auth.rs` |
| Cargo features `database-postgres`, `reverb`, `s3` (Cloudflare R2) | **Aktif** | `apps/backend/Cargo.toml` |
| Endpoint REST API M1.1 (`GET /api/store`, `GET /api/menus`, CRUD Admin `settings`/`menus`/`variants`/`image`) | **Sudah ada & teruji** | `src/http/handlers/store.rs`, `menus.rs`, `admin/`, `tests/store_and_menus.rs` |
| Endpoint REST API M1.2 (`POST /api/delivery-quotes`, `POST /api/orders`, `GET /api/orders/{public_token}`) | **Sudah ada & teruji** | `src/actions/delivery.rs`, `orders.rs`, `src/http/handlers/delivery_quotes.rs`, `orders.rs`, `tests/orders.rs` |
| Endpoint & Workflow M1.3–M1.4 + `[BUG-001]` & `[REQ-003]` (Durable Workflows `AwaitOrderPayment`, `AwaitAddonPayment`, `AwaitDeliverySwitchPayment`, HMAC Payment Webhook, Held Add-on Payment, `PaymentInstruction`, Fulfillment Switches, Admin Orders, 5 Event Reverb `private-admin.orders`) | **Sudah ada & teruji** | `src/workflows/orders.rs`, `src/events/orders.rs`, `src/actions/orders.rs`, `src/http/handlers/`, `tests/workflows_and_admin_orders.rs` |
| Endpoint M1.5 (Auth Member OTP WhatsApp, Google 1-tap, `/api/me`, `/api/auth/logout`, `/api/me/orders`) | **Sudah ada & teruji** | `src/actions/member_auth.rs`, `src/http/handlers/member_auth.rs`, `social_auth.rs`, `src/events/auth.rs`, `tests/member_auth.rs` |
| Adapter Payment Gateway (`[TBD]`), FCM (`[TBD]`), `n8n` (`[TBD]`) | **Rencana Fase 3** | `src/services/`, `src/listeners/` |

---

## 2. Arsitektur Komponen Backend

```mermaid
flowchart LR
    subgraph Customer["Pelanggan (PWA Mobile-First — Tanpa WebSocket)"]
        Guest["Guest / Member Browser"]
    end

    subgraph AdminUI["Dashboard Admin (1 Cabang)"]
        AdminBrowser["Admin Web UI"]
    end

    subgraph Backend["apps/backend (Laravel for Rust 0.4)"]
        HTTP["HTTP Router & Handlers (Axum)"]
        Actions["Domain Actions (src/actions/)"]
        Models["ORM Models & Guards (src/models/)"]
        Queue["Queue Worker & Durable Workflows"]
        Reverb["Reverb WebSocket Server (private-admin.orders)"]
    end

    subgraph Data["Data & Media"]
        PG[("PostgreSQL 16")]
        Storage["Storage (local dev / Cloudflare R2 s3)"]
    end

    subgraph External["Layanan Eksternal [TBD]"]
        PGW["Payment Gateway (QRIS / E-Wallet / VA)"]
        FCM["Firebase Cloud Messaging"]
        N8N["n8n Admin Automation"]
        WA["WhatsApp Warung"]
    end

    Guest -- "REST JSON + Polling Tiket" --> HTTP
    Guest -. "Chat Manual / Share Link Tiket" .-> WA
    AdminBrowser -- "REST JSON (Auth Admin)" --> HTTP
    AdminBrowser <-- "WebSocket Auth + Event Real-Time" --> Reverb

    HTTP --> Actions --> Models --> PG
    HTTP --> Storage
    Actions -- "Dispatch After Commit" --> Queue
    Queue -- "Publish Event Valid" --> Reverb
    Queue --> FCM
    Queue --> N8N
    PGW -- "Signed Webhook" --> HTTP
    Actions -- "Create Invoice" --> PGW
```

**Garis batas anti-spam & keamanan:**
1. Browser pelanggan **tidak pernah** membuka koneksi WebSocket ke Reverb; pembaruan pelanggan cukup lewat FCM, polling ringan/refresh halaman `/orders/{public_token}`, dan WhatsApp.
2. Event WebSocket ke `private-admin.orders` **hanya dikirim setelah transaksi DB commit** untuk pesanan valid (`pesanan_dibuat` / lunas / `Pickup + Bayar di Tempat` / alert penting). Pesanan `menunggu_pembayaran` tidak pernah masuk antrean dapur atau Reverb.

---

## 3. State Machine Status Pesanan

```mermaid
stateDiagram-v2
    [*] --> menunggu_pembayaran : Checkout Online (<= 4 km / out-of-radius)
    [*] --> pesanan_dibuat : Checkout Pickup + Bayar di Tempat

    menunggu_pembayaran --> pesanan_dibuat : Webhook Lunas (sebelum 10m + grace 2m) -> Terbit Tiket #XXX
    menunggu_pembayaran --> kedaluwarsa : Lewat 10m + grace 2m tanpa bayar
    menunggu_pembayaran --> dibatalkan : Dibatalkan sebelum bayar

    kedaluwarsa --> kedaluwarsa : Late Webhook masuk -> needs_admin_review=true (Alert Admin WS)

    pesanan_dibuat --> memasak : Admin mulai masak
    pesanan_dibuat --> dibatalkan : Admin batalkan

    memasak --> proses_pengantaran : Siap diantar / Siap diambil (Pickup)
    memasak --> dibatalkan : Pengecualian Admin via WA

    proses_pengantaran --> selesai : Diterima pelanggan
    selesai --> [*]
    dibatalkan --> [*]
```

---

## 4. Workflow Inti Backend

### Workflow 1 — Katalog Dinamis & Kalkulasi Ongkir (`Rp4.000/km`)

1. Client memuat daftar menu aktif (`menus.is_active = true`) beserta `menu_variants` terurut (`sort_order`) dan ringkasan `settings` (`is_open`, `open_hours_text`, `max_delivery_radius_meters`, `delivery_rate_per_km`).
2. Saat pelanggan memilih metode `Antar`, browser mengirim koordinat `(lat, lng)` ke endpoint quote ongkir.
3. Server menghitung jarak dari `settings.(store_lat, store_lng)` dalam meter (`distance_meters`), lalu memanggil `Setting::delivery_fee_for_meters`:
   - Rumus integer eksak tanpa `ceil` dan tanpa minimum 1 km: `(distance_meters.max(0) * delivery_rate_per_km + 500) / 1000`.
   - Verifikasi nilai acuan: `10 m -> Rp40`, `500 m -> Rp2.000`, `1.000 m -> Rp4.000`, `4.000 m -> Rp16.000`.
4. Server mengecek `Setting::is_out_of_radius(distance_meters)`:
   - `<= max_delivery_radius_meters`: lanjut alur delivery otomatis.
   - `> max_delivery_radius_meters`: tandai `is_out_of_radius = true` dan arahkan ke alur konfirmasi kurir pihak ketiga via WA (Workflow 4).

---

### Workflow 2 — Checkout Online, Countdown 10 Menit + Grace Period 2 Menit & Webhook

```mermaid
sequenceDiagram
    actor Guest as Pelanggan (Guest/Member)
    participant API as HTTP Handler & Action
    participant DB as PostgreSQL 16
    participant WF as Durable Workflow (AwaitOrderPayment)
    participant PGW as Payment Gateway [TBD]
    participant AdminWS as Reverb Admin (private-admin.orders)

    Guest->>API: POST /api/orders (items, delivery/pickup, payment_method online)
    API->>DB: Cek settings.is_open & hitung ulang harga dari menus/menu_variants
    API->>PGW: Buat invoice pembayaran penuh (expired 10 menit)
    API->>DB: Insert orders (menunggu_pembayaran, ticket=NULL) + order_items + order_events
    API->>WF: Start AwaitOrderPayment(order_id)
    API-->>Guest: 201 Created (public_token, payment_url/QR, payment_expires_at)

    Note over AdminWS: Belum ada event ke dapur/Admin WS selama menunggu_pembayaran

    alt Webhook lunas masuk <= 10 menit + grace 2 menit
        PGW->>API: POST /api/webhooks/payments (signature verified)
        API->>DB: Tx: Kunci counter harian -> terbit ticket_number (#XXX), status=pesanan_dibuat, payment_status=paid
        API->>WF: Resume / batalkan timer expire
        API->>AdminWS: Broadcast OrderConfirmed (after commit)
    else Timeout 10 menit + grace 2 menit terlewati
        WF->>DB: Cek jika masih menunggu_pembayaran -> status=kedaluwarsa, payment_status=expired
        Note over WF: Jika late webhook masuk belakangan -> needs_admin_review=true + Alert Admin WS
    end
```

**Invarian penting:**
- **Server-side pricing:** Server selalu menghitung `unit_price`, `line_total`, `subtotal`, `delivery_fee`, dan `total_amount` dari database, tidak pernah mengambil harga dari payload browser.
- **Idempotensi webhook:** Webhook diverifikasi lewat HMAC/signature provider dan dicocokkan dengan `orders.payment_reference`; pemrosesan ulang webhook yang sama tidak boleh menerbitkan tiket ganda.
- **Late payment safety:** Jika pembayaran tetap masuk setelah `status = kedaluwarsa`, uang pelanggan tidak diabaikan — handler menandai `payment_status = needs_admin_review`, `needs_admin_review = true`, mencatat `order_events(event_type = "late_payment_review")`, dan mendorong notifikasi prioritas ke `private-admin.orders`.

---

### Workflow 3 — Checkout `Pickup + Bayar di Tempat` & Pemisahan Antrean

1. Hanya diizinkan jika `fulfillment_method == pickup` dan `payment_method == cash_on_pickup`. (Kombinasi `delivery + cash_on_pickup` ditolak `422`.)
2. Jika pelanggan mengisi `scheduled_pickup_at`, server menyimpan `queue_kind = scheduled_pickup`; jika ambil sekarang, `queue_kind = now`.
3. Dalam 1 transaksi database, server langsung menerbitkan `ticket_number` (`#XXX`), mengisi `status = pesanan_dibuat`, `payment_status = cash_on_pickup`, menulis `order_events`, dan (setelah commit) mem-broadcast ke `private-admin.orders`.
4. **Perhitungan *"X orang menunggu"*:**
   - Hanya berlaku untuk pesanan `queue_kind = 'now'` dengan `status = 'pesanan_dibuat'`.
   - Menghitung jumlah baris pada `orders` di mana `ticket_date = current.ticket_date`, `queue_kind = 'now'`, `status IN ('pesanan_dibuat', 'memasak')`, dan `ticket_number < current.ticket_number`.
   - Pesanan `scheduled_pickup` dipisahkan sepenuhnya agar antrean langsung tidak meleset.

---

### Workflow 4 — Pesanan Luar Radius (`> 4 km`, Kurir Pihak Ketiga)

1. Saat `distance_meters > settings.max_delivery_radius_meters`, order disimpan dengan `is_out_of_radius = true`, `status = menunggu_pembayaran`, dan **`payment_expires_at = NULL`** (timer 10 menit **belum berjalan**).
2. Backend mengembalikan instruksi + tautan WhatsApp prefilled ke `settings.admin_whatsapp` dengan `public_token`, alamat, dan daftar item.
3. Admin berkoordinasi memilih kurir pihak ketiga, lalu menginput ongkir final melalui endpoint admin -> saat admin mengonfirmasi tagihan, barulah `payment_expires_at` (`now + 10m`) dan Durable Workflow timer pembayaran dimulai.

---

### Workflow 5 — `+ Tambah Pesanan` vs `Buat Pesanan Baru`

Aturan dijaga oleh `Order::can_add_items_on_same_ticket(payment_method, settings.max_add_on_count)`:

| Kondisi Pesanan Saat Ini | Perilaku Backend |
| :--- | :--- |
| `status == menunggu_pembayaran` | Bebas ubah item & hitung ulang total langsung di order yang sama |
| `status == pesanan_dibuat` & metode online **sama** & tidak ada `pending_addon` & `addon_count < max_add_on_count` | Simpan tagihan tertahan di tabel `order_addons` (`status = pending_payment`, `expires_at = now + 10m`) dan jalankan `AwaitAddonPayment` (`10m + grace 2m`) **tanpa** mengubah `order_items`, total order, maupun mengirim alert dapur/Reverb. Setelah webhook `addon_public_token` lunas: insert `order_items` baru (`addon_batch = addon_count + 1`), update `subtotal`/`total_amount`, naikkan `addon_count`, set `has_addon_alert = true`, catat `order_events("addon_added")`, dan broadcast **`"Tambahan item"`** ke Admin WS — **nomor tiket & posisi antrean tetap sama**. Jika pembayaran masuk terlambat pasca-`expired` atau setelah order pindah ke `memasak`, tandai `needs_admin_review = true` + alert Admin WS |
| `status == pesanan_dibuat` & metode bayar **berbeda** (mis. QRIS -> tunai, atau `cash_on_pickup`) | Tolak penambahan ke tiket sama (`422`), kembalikan kode `require_new_order` agar UI mengarahkan ke **`Buat Pesanan Baru`** |
| `status == memasak` | Tolak perubahan mandiri (`422`); hanya admin yang bisa menyesuaikan setelah persetujuan WA |
| `status IN (proses_pengantaran, selesai, dibatalkan, kedaluwarsa)` | Terkunci (`422`), arahkan ke WA |

---

### Workflow 6 — Ganti Metode Penerimaan (`Antar <-> Pickup`)

Aturan dijaga oleh `Order::can_switch_fulfillment_method()`:

- **Boleh mandiri:** `menunggu_pembayaran`, `pesanan_dibuat`, `memasak`.
- **Terkunci mutlak (`422`):** `proses_pengantaran`, `selesai`, `dibatalkan`, `kedaluwarsa` (tidak bisa dinego admin).

```mermaid
flowchart TD
    Req["Request Ganti Metode"] --> Lock{"can_switch_fulfillment_method()?"}
    Lock -- "Tidak (Proses Pengantaran / Selesai)" --> Reject["422 Locked Mutlak"]
    Lock -- "Ya" --> Dir{"Arah Perubahan"}

    Dir -- "Pickup -> Antar" --> Radius{"Jarak <= 4 km?"}
    Radius -- "Tidak (> 4 km)" --> OutRadius["Pause countdown, arahkan ke Admin WA (kurir pihak ke-3)"]
    Radius -- "Ya (<= 4 km)" --> PaySwitch["Set pending_delivery_switch_expires_at = now + 10m & mulai Workflow AwaitDeliverySwitchPayment"]
    PaySwitch --> PaidCheck{"Bayar penuh makanan + ongkir <= 10m?"}
    PaidCheck -- "Lunas" --> DoneDeliv["Ubah ke delivery, clear pending timer, notif Admin WS"]
    PaidCheck -- "Timeout" --> Revert["Otomatis kembali ke pickup, clear pending timer"]

    Dir -- "Antar (lunas) -> Pickup" --> RefundFlag["Ubah ke pickup, set delivery_fee_refund_pending = true, catat order_events, notif Admin WS (refund ongkir tunai/WA)"]
```

---

### Workflow 7 — Real-Time Admin WebSocket (`Reverb`), `n8n` & Notifikasi Pelanggan

1. **Otorisasi Channel (`src/routes/channels.rs`):**
   - Hanya 1 channel privat yang terdaftar: `private-admin.orders`.
   - Callback mengekstrak `Authenticated<User>` (otomatis `403` untuk guest) lalu memverifikasi `user.is_admin` (`403` untuk member biasa).
2. **Alur Broadcast:**
   - Event Rust (`OrderConfirmed`, `OrderAddonAdded`, `OrderMethodSwitched`, `OrderLatePaymentFlagged`, `OrderStatusChanged`) memakai `#[event(broadcast(private = "admin.orders"))]` dan dikirim melalui Queue **setelah transaksi DB commit**.
   - Listener terpisah dapat meneruskan payload JSON yang sama ke `N8N_ADMIN_WEBHOOK_URL` (`[TBD]`) secara asinkron lewat Queue Job agar kegagalan `n8n` tidak memblokir transaksi utama.
3. **Alur Pembaruan Pelanggan:**
   - Setiap perubahan status oleh Admin (`Pesanan Dibuat -> Memasak -> Proses Pengantaran -> Selesai`) memicu queued job FCM (jika pelanggan mengaktifkan notifikasi browser/PWA) dan langsung terbaca saat pelanggan refresh/polling `GET /api/orders/{public_token}`.

---

## 5. Desain Durable Workflows & Queue (`Laravel for Rust 0.4`)

Laravel for Rust menyediakan fitur bawaan **Durable Workflows** (`laravel::workflow::workflow`) yang berjalan di atas Queue Worker PostgreSQL yang sudah ada (tanpa infrastruktur tambahan):

- **Aktivasi:** Tabel workflow sudah terpasang lewat migrasi `2026_12_20_000008_create_workflow_tables.rs` (`laravel::workflow::tables!()`).
- **3 Workflow Aktif (`src/workflows/orders.rs`):**
  1. `AwaitOrderPayment` — tidur/menunggu hingga `payment_countdown_seconds + payment_grace_seconds` (default `10m + 2m`); menandai `kedaluwarsa` jika masih `menunggu_pembayaran` saat tenggat habis.
  2. `AwaitAddonPayment` — menunggu hingga `payment_countdown_seconds + payment_grace_seconds` (`10m + 2m`) untuk tagihan `+ Tambah Pesanan` di `order_addons`; menandai `expired` jika belum lunas tanpa menyentuh dapur.
  3. `AwaitDeliverySwitchPayment` — menunggu maksimal `10 menit` untuk pelunasan `Pickup -> Antar`; otomatis mengembalikan pesanan ke `pickup` jika timeout.
- **Keuntungan:** Tahan restart server/deploy, dapat diuji deterministik lewat `app.travel(12.minutes())`, dan tidak menahan thread worker selama menunggu.

---

## 6. Rancangan Kontrak REST API JSON (Rencana Milestone 1)

> **Catatan:** Seluruh endpoint Fase 1 MVP (M1.1–M1.5), Admin Auth (`[REQ-002]`), Held Add-on (`[BUG-001]`), dan Payment Instructions (`[REQ-003]`) sudah aktif dan teruji (`28/28` tes lulus). Lihat detail payload & status terbaru di [docs/handover.md](handover.md).

### 6.1 Endpoint Publik & Guest

| Method | Path | Fungsi |
| :--- | :--- | :--- |
| `GET` | `/up` | Health check bawaan (**sudah aktif**) |
| `GET` | `/api/version` | Versi framework (**sudah aktif**) |
| `GET` | `/api/store` | Status warung (`is_open`, `open_hours_text`, `delivery_rate_per_km`, `max_delivery_radius_meters`, `admin_whatsapp`) |
| `GET` | `/api/menus` | Katalog menu aktif + `variants`, filter query `?category=makanan\|minuman` |
| `POST` | `/api/delivery-quotes` | Hitung jarak, ongkir (`Rp4.000/km`), dan status `is_out_of_radius` |
| `POST` | `/api/orders` | Buat pesanan baru (Guest/Member), rate-limited |
| `GET` | `/api/orders/{public_token}` | Detail tiket, status, rincian item, `waiting_count` (`Antrean Sekarang`), countdown, & aksi yang diizinkan |
| `POST` | `/api/orders/{public_token}/addons` | Ajukan `+ Tambah Pesanan` pada tiket sama (khusus `pesanan_dibuat` + metode online sama) |
| `POST` | `/api/orders/{public_token}/fulfillment-switches` | Ajukan ganti metode `Antar <-> Pickup` (diblokir mutlak saat `proses_pengantaran`+) |
| `POST` | `/api/webhooks/payments/{provider}` | Webhook verifikasi bayar dari payment gateway (`[TBD]`), verifikasi signature + idempoten |

### 6.2 Endpoint Member (Opsional — Promo & Riwayat — Sudah Aktif)

| Method | Path | Fungsi |
| :--- | :--- | :--- |
| `POST` | `/api/auth/whatsapp/otp` | Kirim/terbitkan OTP WhatsApp 6 digit (TTL 5m, throttle `5/min`) |
| `POST` | `/api/auth/whatsapp/verify` | Verifikasi OTP (maks 5 salah, throttle `10/min`) & login sesi member |
| `GET` | `/auth/google/redirect` & `/auth/google/callback` | Login Google 1-tap via `laravel::auth::social` (redirect balik ke `FRONTEND_URL/promo?auth=...`) |
| `GET` | `/api/me` | Cek sesi member aktif (`has_promo_access: true`) |
| `POST` | `/api/auth/logout` | Logout sesi member aktif (`204 No Content`) |
| `GET` | `/api/me/orders` | Riwayat pesanan milik member terautentikasi |

### 6.3 Endpoint Admin (Session Cookie + `Authenticated<User>` + `user.is_admin`)

| Method | Path | Fungsi |
| :--- | :--- | :--- |
| `POST` | `/api/admin/login` | Login sesi Admin (throttle `5/min`, `403` non-admin), mengembalikan `reverb.csrf_token` |
| `GET` | `/api/admin/me` | Cek sesi Admin aktif & ambil `reverb.csrf_token` |
| `POST` | `/api/admin/logout` | Logout & hapus sesi Admin (`204 No Content`) |
| `POST` | `/broadcasting/auth` | Otorisasi WebSocket `private-admin.orders` (wajib cookie sesi + `X-CSRF-TOKEN`, CORS `credentials: true`) |
| `GET` | `/api/admin/orders` | Daftar order aktif (terpisah `Antrean Sekarang` vs `Pickup Terjadwal`, + filter alert `needs_admin_review` / `has_addon_alert`) |
| `PATCH` | `/api/admin/orders/{order}/status` | Ubah status (`pesanan_dibuat -> memasak -> proses_pengantaran -> selesai / dibatalkan`) |
| `PATCH` | `/api/admin/orders/{order}/out-of-radius` | Tetapkan ongkir kurir pihak ketiga & mulai countdown pembayaran |
| `PATCH` | `/api/admin/settings` | Toggle `is_open`, update koordinat warung, radius, jam buka, nomor WA, batas add-on |
| `GET` / `POST` / `PATCH` / `DELETE` | `/api/admin/menus` & `/api/admin/menus/{menu}/variants` | CRUD menu dinamis, toggle stok, upload foto (disk lokal / Cloudflare R2) |

---

## 7. Susunan Modul Target (`apps/backend/src/`)

Mengikuti konvensi [apps/backend/AGENTS.md](../apps/backend/AGENTS.md) — tipis, langsung, tanpa lapisan abstraksi spekulatif:

```text
apps/backend/src/
├── actions/
│   ├── orders.rs          # create, confirm_payment, expire, add_items, switch_fulfillment, advance_status
│   ├── member_auth.rs     # normalize_whatsapp, request/verify OTP, find_or_create_google_user
│   └── delivery.rs        # calculate_distance_meters, quote_delivery
├── console/
│   └── admin.rs           # admin:create (buat/promosikan akun admin lokal tanpa hardcode)
├── events/
│   ├── auth.rs            # WhatsAppOtpIssued
│   └── orders.rs          # OrderConfirmed, OrderAddonAdded, OrderMethodSwitched, OrderLatePaymentFlagged, OrderStatusChanged
├── http/handlers/
│   ├── store.rs           # Publik: show (+ payment.gateway_configured & auth providers)
│   ├── menus.rs           # Publik: index
│   ├── delivery_quotes.rs # Publik: store
│   ├── orders.rs          # Publik: store, show (+ payment.instruction & pending_addon.payment_instruction)
│   ├── order_addons.rs    # Sub-resource: store (held payment via order_addons)
│   ├── order_switches.rs  # Sub-resource: store
│   ├── payment_webhooks.rs# Webhook: store (order, delivery switch, & addon)
│   ├── member_auth.rs     # Member: OTP WA, /api/me, /api/auth/logout, /api/me/orders
│   ├── social_auth.rs     # Web: /auth/google/redirect & /auth/google/callback
│   └── admin/             # sessions, orders, order_statuses, out_of_radius_orders, menus, menu_variants, menu_images, settings
├── listeners/
│   └── auth.rs            # Log OTP lokal (siap disambung gateway WA [TBD])
├── models/                # 8 model (user, setting, menu, menu_variant, order, order_item, order_addon, order_event)
├── routes/
│   ├── api.rs
│   ├── channels.rs        # private-admin.orders
│   └── web.rs
└── workflows/
    └── orders.rs          # AwaitOrderPayment, AwaitAddonPayment, AwaitDeliverySwitchPayment
```
