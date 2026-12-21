# Skema Database — Kerso Tandhok

- **Database Engine:** PostgreSQL 16 (`postgres:16-alpine` lokal via Docker; target produksi Neon / Supabase)
- **Framework ORM & Schema Builder:** Laravel for Rust `0.4` (`laravel::db::Transaction`, `#[model]`)
- **Sumber Kebenaran Kode:** `apps/backend/database/migrations/` & `apps/backend/src/models/`
- **Status:** **14 migrasi aktif** (5 migrasi framework termasuk `workflow_*` + 9 migrasi domain termasuk `order_addons` & `payment_instruction`), sudah terverifikasi di PostgreSQL 16 & `cargo test` (`28/28` lulus)

---

## 1. Diagram Relasi Entitas (ERD)

```mermaid
erDiagram
    users ||--o{ orders : "optional member (user_id)"
    menus ||--o{ menu_variants : "has many (menu_id)"
    orders ||--o{ order_items : "has many (order_id)"
    orders ||--o{ order_addons : "held add-on bills (order_id)"
    orders ||--o{ order_events : "audit log (order_id)"
    menus ||--o{ order_items : "nullable ref (menu_id)"
    menu_variants ||--o{ order_items : "nullable ref (menu_variant_id)"

    users {
        bigint id PK
        string name
        string email UK
        string whatsapp UK
        string provider
        string provider_id
        boolean is_admin
        string password
    }

    settings {
        bigint id PK
        string store_name
        boolean is_open
        double store_lat
        double store_lng
        int delivery_rate_per_km
        int max_delivery_radius_meters
        int payment_countdown_seconds
        int payment_grace_seconds
        smallint max_add_on_count
        boolean daily_ticket_reset
        string admin_whatsapp
        string open_hours_text
    }

    menus {
        bigint id PK
        string name
        string slug UK
        string category
        text description
        int base_price
        string badge
        string image_url
        boolean is_available
        boolean is_active
        int sort_order
    }

    menu_variants {
        bigint id PK
        bigint menu_id FK
        string name
        string group_name
        int price_delta
        boolean is_default
        boolean is_available
        int sort_order
    }

    orders {
        bigint id PK
        uuid public_token UK
        bigint user_id FK
        date ticket_date
        int ticket_number
        string customer_name
        string customer_whatsapp
        string fulfillment_method
        string queue_kind
        timestamp scheduled_pickup_at
        int delivery_distance_meters
        boolean is_out_of_radius
        int delivery_fee
        int subtotal
        int discount_amount
        int total_amount
        string payment_method
        string payment_status
        string payment_reference
        timestamp payment_expires_at
        string status
        boolean needs_admin_review
        boolean has_addon_alert
        smallint addon_count
        timestamp pending_delivery_switch_expires_at
        boolean delivery_fee_refund_pending
    }

    order_items {
        bigint id PK
        bigint order_id FK
        bigint menu_id FK
        bigint menu_variant_id FK
        string menu_name
        string variant_name
        int unit_price
        int quantity
        int line_total
        string notes
        smallint addon_batch
    }

    order_addons {
        bigint id PK
        uuid public_token UK
        bigint order_id FK
        string payment_method
        string status
        int total_amount
        jsonb items_payload
        string payment_provider
        string payment_reference
        timestamp expires_at
        timestamp paid_at
        smallint addon_batch
    }

    order_events {
        bigint id PK
        bigint order_id FK
        string event_type
        string from_status
        string to_status
        string actor_type
        jsonb payload
        timestamp created_at
    }
```

---

## 2. Konvensi Desain Data

- **Mata Uang Rupiah (`INTEGER`):** Semua nominal uang (`base_price`, `price_delta`, `delivery_fee`, `subtotal`, `discount_amount`, `total_amount`, `unit_price`, `line_total`, `delivery_rate_per_km`) disimpan sebagai bilangan bulat Rupiah tanpa desimal untuk mencegah galat *floating-point*.
- **Waktu UTC:** Seluruh kolom `timestamp` ditulis Laravel dalam UTC dan dibaca via `laravel::now()` (bukan `SystemTime::now()`) agar uji batas waktu (*time travel*) deterministik.
- **Snapshot Riwayat Order:** `order_items` menyimpan `menu_name`, `variant_name`, `unit_price`, dan `line_total` pada saat transaksi dibuat; `menu_id` dan `menu_variant_id` bersifat `ON DELETE SET NULL` sehingga edit/hapus menu oleh admin tidak merusak histori pesanan.
- **Guest-First + Tiket Publik:** `orders.user_id` bersifat nullable (`NULL` untuk Guest). Akses publik halaman tiket memakai `orders.public_token` (`UUIDv7`, `route_key = "public_token"`) agar ID sekuensial tidak terekspos.
- **Forward-Only Migrations:** Laravel for Rust tidak menggunakan `down()` / rollback. Perubahan skema yang sudah rilis wajib memakai file migrasi maju baru.

---

## 3. Spesifikasi Detail Tabel Domain

### 3.1 `users`
- **Migrasi:**
  - `0001_01_01_000000_create_users_table.rs` (bawaan framework)
  - `2026_12_20_000001_add_member_and_admin_fields_to_users_table.rs`
- **Model Rust:** [apps/backend/src/models/user.rs](../apps/backend/src/models/user.rs) (`User`, `UserFactory`)
- **Fungsi:** Akun Admin tunggal (`is_admin = true`) dan Member terdaftar (login Google 1-tap / OTP WhatsApp) untuk klaim promo & riwayat. Pelanggan Guest tidak perlu masuk tabel ini.

| Kolom | Tipe SQL | Nullable | Default | Keterangan & Constraint |
| :--- | :--- | :--- | :--- | :--- |
| `id` | `BIGSERIAL` | Tidak | auto | Primary Key (`u64` di Rust) |
| `name` | `VARCHAR(255)` | Tidak | — | Nama pengguna |
| `email` | `VARCHAR(255)` | Tidak | — | `UNIQUE` |
| `email_verified_at` | `TIMESTAMP` | Ya | `NULL` | Waktu verifikasi email |
| `password` | `VARCHAR(255)` | Ya | `NULL` | Diubah nullable untuk login passwordless (Google / OTP WA); `#[serde(skip)]` |
| `remember_token` | `VARCHAR(100)` | Ya | `NULL` | Token sesi remember me; `#[serde(skip)]` |
| `whatsapp` | `VARCHAR(255)` | Ya | `NULL` | `UNIQUE` — nomor WA member OTP |
| `provider` | `VARCHAR(255)` | Ya | `NULL` | Provider OAuth (`google`, dll., enum `laravel::auth::social::Provider`) |
| `provider_id` | `VARCHAR(255)` | Ya | `NULL` | ID pengguna di provider OAuth; `UNIQUE (provider, provider_id)` |
| `is_admin` | `BOOLEAN` | Tidak | `false` | Menentukan akses dashboard & channel WebSocket `private-admin.orders` |
| `created_at`, `updated_at` | `TIMESTAMP` | Ya | — | Managed oleh `#[model]` |

---

### 3.2 `settings`
- **Migrasi:** `2026_12_20_000002_create_settings_table.rs`
- **Model Rust:** [apps/backend/src/models/setting.rs](../apps/backend/src/models/setting.rs) (`Setting`)
- **Fungsi:** Konfigurasi operasional tunggal 1 cabang warung (semua data `[TBD]` dapat diisi admin tanpa deploy ulang). Di-seed 1 baris default oleh [database/seeders/mod.rs](../apps/backend/database/seeders/mod.rs).

| Kolom | Tipe SQL | Nullable | Default | Keterangan & Constraint |
| :--- | :--- | :--- | :--- | :--- |
| `id` | `BIGSERIAL` | Tidak | auto | Primary Key |
| `store_name` | `VARCHAR(255)` | Tidak | `'Kerso Tandhok'` | Nama warung |
| `is_open` | `BOOLEAN` | Tidak | `true` | Toggle Buka / Tutup warung dari admin |
| `store_lat` | `DOUBLE PRECISION` | Ya | `NULL` | `[TBD]` Latitude GPS warung |
| `store_lng` | `DOUBLE PRECISION` | Ya | `NULL` | `[TBD]` Longitude GPS warung |
| `delivery_rate_per_km` | `INTEGER` | Tidak | `4000` | Tarif ongkir per km (`CHECK >= 0`) |
| `max_delivery_radius_meters` | `INTEGER` | Tidak | `4000` | Radius standar delivery otomatis 4 km (`CHECK > 0`) |
| `payment_countdown_seconds` | `INTEGER` | Tidak | `600` | Hitung mundur pembayaran 10 menit (`CHECK > 0`) |
| `payment_grace_seconds` | `INTEGER` | Tidak | `120` | Grace period webhook server 2 menit (`CHECK >= 0`) |
| `max_add_on_count` | `SMALLINT` | Ya | `1` | Batas `+ Tambah Pesanan` per tiket (`NULL` = tanpa batas, `[TBD]`) |
| `daily_ticket_reset` | `BOOLEAN` | Tidak | `true` | Reset harian nomor tiket `#001` (`[TBD]`) |
| `admin_whatsapp` | `VARCHAR(255)` | Ya | `NULL` | `[TBD]` Nomor WA resmi admin warung |
| `open_hours_text` | `VARCHAR(255)` | Ya | `NULL` | `[TBD]` Teks jam buka/tutup untuk UI |
| `created_at`, `updated_at` | `TIMESTAMP` | Ya | — | Managed oleh `#[model]` |

---

### 3.3 `menus`
- **Migrasi:** `2026_12_20_000003_create_menus_table.rs`
- **Model Rust:** [apps/backend/src/models/menu.rs](../apps/backend/src/models/menu.rs) (`Menu`, `MenuCategory`)
- **Fungsi:** Katalog menu dinamis (awal 4 item: Soto, Kopi, Teh, Es Jeruk + paket hemat; terbuka untuk item ke-5 dst.).

| Kolom | Tipe SQL | Nullable | Default | Keterangan & Constraint |
| :--- | :--- | :--- | :--- | :--- |
| `id` | `BIGSERIAL` | Tidak | auto | Primary Key |
| `name` | `VARCHAR(255)` | Tidak | — | Nama menu |
| `slug` | `VARCHAR(255)` | Tidak | — | `UNIQUE` |
| `category` | `VARCHAR` (enum) | Tidak | — | `'makanan'` \| `'minuman'` |
| `description` | `TEXT` | Ya | `NULL` | Deskripsi singkat menu |
| `base_price` | `INTEGER` | Tidak | `0` | Harga dasar Rupiah (`CHECK >= 0`) |
| `badge` | `VARCHAR(255)` | Ya | `NULL` | Label lokal (`Best Seller`, `Hangat`, `Segar`, `Paket Hemat`) |
| `image_url` | `VARCHAR(255)` | Ya | `NULL` | URL foto (disk lokal `/storage` atau Cloudflare R2) |
| `is_available` | `BOOLEAN` | Tidak | `true` | Toggle stok tersedia / habis |
| `is_active` | `BOOLEAN` | Tidak | `true` | Soft-disable dari katalog pelanggan |
| `sort_order` | `INTEGER` | Tidak | `0` | Urutan tampil katalog |
| `created_at`, `updated_at` | `TIMESTAMP` | Ya | — | Managed oleh `#[model]` |

- **Indeks:** `menus_is_active_category_sort_order_index (is_active, category, sort_order)` untuk query tab `Semua | Makanan | Minuman`.

---

### 3.4 `menu_variants`
- **Migrasi:** `2026_12_20_000004_create_menu_variants_table.rs`
- **Model Rust:** [apps/backend/src/models/menu_variant.rs](../apps/backend/src/models/menu_variant.rs) (`MenuVariant`)
- **Fungsi:** Varian porsi/suhu (`Panas` / `Es` / `Porsi Biasa` / `Jumbo`) dan paket hemat (diskon via `price_delta` negatif jika diperlukan).

| Kolom | Tipe SQL | Nullable | Default | Keterangan & Constraint |
| :--- | :--- | :--- | :--- | :--- |
| `id` | `BIGSERIAL` | Tidak | auto | Primary Key |
| `menu_id` | `BIGINT` | Tidak | — | FK -> `menus.id` (`ON DELETE CASCADE`) |
| `name` | `VARCHAR(255)` | Tidak | — | Nama varian |
| `group_name` | `VARCHAR(255)` | Ya | `NULL` | Kelompok opsi (`Suhu`, `Porsi`, `Paket`) |
| `price_delta` | `INTEGER` | Tidak | `0` | Selisih harga Rupiah terhadap `menus.base_price` (boleh negatif untuk diskon paket) |
| `is_default` | `BOOLEAN` | Tidak | `false` | Varian terpilih otomatis di sheet detail |
| `is_available` | `BOOLEAN` | Tidak | `true` | Ketersediaan varian |
| `sort_order` | `INTEGER` | Tidak | `0` | Urutan tampil varian |
| `created_at`, `updated_at` | `TIMESTAMP` | Ya | — | Managed oleh `#[model]` |

- **Indeks:** `menu_variants_menu_id_sort_order_index (menu_id, sort_order)`.

---

### 3.5 `orders`
- **Migrasi:** `2026_12_20_000005_create_orders_table.rs`
- **Model Rust:** [apps/backend/src/models/order.rs](../apps/backend/src/models/order.rs) (`Order`, `FulfillmentMethod`, `QueueKind`, `PaymentMethod`, `PaymentStatus`, `OrderStatus`)
- **Fungsi:** Entitas transaksi utama beserta aturan antrean, ongkir, pembayaran tunggal, `+ Tambah Pesanan`, dan ganti metode `Antar <-> Pickup`.

| Kolom | Tipe SQL | Nullable | Default | Keterangan & Constraint |
| :--- | :--- | :--- | :--- | :--- |
| `id` | `BIGSERIAL` | Tidak | auto | Primary Key internal |
| `public_token` | `UUID` | Tidak | — | `UNIQUE`, `UUIDv7` — kunci URL tiket publik & `localStorage` |
| `user_id` | `BIGINT` | Ya | `NULL` | FK -> `users.id` (`ON DELETE SET NULL`), `NULL` untuk Guest |
| `ticket_date` | `DATE` | Ya | `NULL` | Tanggal antrean tiket (diisi saat masuk `pesanan_dibuat`) |
| `ticket_number` | `INTEGER` | Ya | `NULL` | Nomor urut `#001` dst.; `UNIQUE (ticket_date, ticket_number)` — PostgreSQL mengizinkan banyak `NULL` untuk order yang belum dibayar |
| `customer_name` | `VARCHAR(255)` | Tidak | — | Nama pemesan |
| `customer_whatsapp` | `VARCHAR(255)` | Tidak | — | Nomor WA pemesan |
| `fulfillment_method` | `VARCHAR` (enum) | Tidak | — | `'pickup'` \| `'delivery'` |
| `queue_kind` | `VARCHAR` (enum) | Tidak | `'now'` | `'now'` (`Antrean Sekarang`) \| `'scheduled_pickup'` (`Pickup Terjadwal`) |
| `scheduled_pickup_at` | `TIMESTAMP` | Ya | `NULL` | Jadwal ambil khusus `scheduled_pickup` |
| `delivery_address` | `TEXT` | Ya | `NULL` | Alamat/patokan pengantaran |
| `delivery_lat`, `delivery_lng` | `DOUBLE PRECISION` | Ya | `NULL` | Koordinat GPS pelanggan |
| `delivery_distance_meters` | `INTEGER` | Ya | `NULL` | Jarak terhitung dari warung (meter) |
| `is_out_of_radius` | `BOOLEAN` | Tidak | `false` | `true` jika `> max_delivery_radius_meters` (kurir pihak ke-3 via WA) |
| `delivery_fee` | `INTEGER` | Tidak | `0` | Ongkir Rupiah (`CHECK >= 0`) |
| `subtotal` | `INTEGER` | Tidak | `0` | Total item Rupiah (`CHECK >= 0`) |
| `discount_amount` | `INTEGER` | Tidak | `0` | Potongan promo Rupiah (`CHECK >= 0`) |
| `total_amount` | `INTEGER` | Tidak | `0` | `subtotal - discount_amount + delivery_fee` (`CHECK >= 0`) |
| `payment_method` | `VARCHAR` (enum) | Tidak | — | `'qris'` \| `'ewallet'` \| `'va'` \| `'cash_on_pickup'` (1 pesanan = 1 metode bayar) |
| `payment_status` | `VARCHAR` (enum) | Tidak | `'unpaid'` | `'unpaid'` \| `'paid'` \| `'expired'` \| `'needs_admin_review'` \| `'cash_on_pickup'` \| `'refunded'` |
| `payment_provider` | `VARCHAR(255)` | Ya | `NULL` | `[TBD]` Nama gateway (`midtrans` / `xendit` / `mayar`) |
| `payment_reference` | `VARCHAR(255)` | Ya | `NULL` | `INDEX` — ID transaksi/invoice eksternal untuk idempotensi webhook |
| `payment_instruction` | `JSONB` | Ya | `NULL` | Migrasi `2026_12_20_000010` — instruksi bayar provider-agnostic (`PaymentInstruction`: `checkout_url`, `qris_payload`, `qris_image_url`, `va_bank`, `va_number`) |
| `payment_expires_at` | `TIMESTAMP` | Ya | `NULL` | Akhir countdown 10 menit (`NULL` saat `is_out_of_radius = true` menunggu WA admin) |
| `paid_at` | `TIMESTAMP` | Ya | `NULL` | Timestamp konfirmasi lunas |
| `status` | `VARCHAR` (enum) | Tidak | `'menunggu_pembayaran'` | `'menunggu_pembayaran'` \| `'pesanan_dibuat'` \| `'memasak'` \| `'proses_pengantaran'` \| `'selesai'` \| `'dibatalkan'` \| `'kedaluwarsa'` |
| `needs_admin_review` | `BOOLEAN` | Tidak | `false` | Flag `Perlu Cek Admin` (mis. webhook bayar masuk setelah expired) |
| `has_addon_alert` | `BOOLEAN` | Tidak | `false` | Flag notifikasi `"Tambahan item"` untuk admin |
| `addon_count` | `SMALLINT` | Tidak | `0` | Jumlah kali `+ Tambah Pesanan` pada tiket sama (`CHECK >= 0`) |
| `pending_delivery_switch_expires_at` | `TIMESTAMP` | Ya | `NULL` | Batas 10 menit bayar penuh saat ganti `Pickup -> Antar` |
| `delivery_fee_refund_pending` | `BOOLEAN` | Tidak | `false` | Penanda ongkir dikembalikan tunai/WA saat ganti `Antar (lunas) -> Pickup` |
| `notes` | `TEXT` | Ya | `NULL` | Catatan umum pesanan |
| `created_at`, `updated_at` | `TIMESTAMP` | Ya | — | Managed oleh `#[model]` |

- **Indeks Khusus:**
  - `UNIQUE (ticket_date, ticket_number)` — menjamin nomor tiket harian unik tanpa memblokir banyak order `menunggu_pembayaran` (`NULL`).
  - `INDEX (status, queue_kind, ticket_date, ticket_number)` — mempercepat hitung waiting count *"X orang menunggu"* (hanya `queue_kind = 'now'`) & urutan Kanban Admin.
  - `INDEX (payment_status, payment_expires_at)` — mempercepat deteksi tagihan yang melewati countdown + grace period.

---

### 3.6 `order_items`
- **Migrasi:** `2026_12_20_000006_create_order_items_table.rs`
- **Model Rust:** [apps/backend/src/models/order_item.rs](../apps/backend/src/models/order_item.rs) (`OrderItem`)
- **Fungsi:** Baris item pesanan termasuk snapshot harga & penanda batch `+ Tambah Pesanan`.

| Kolom | Tipe SQL | Nullable | Default | Keterangan & Constraint |
| :--- | :--- | :--- | :--- | :--- |
| `id` | `BIGSERIAL` | Tidak | auto | Primary Key |
| `order_id` | `BIGINT` | Tidak | — | FK -> `orders.id` (`ON DELETE CASCADE`) |
| `menu_id` | `BIGINT` | Ya | `NULL` | FK -> `menus.id` (`ON DELETE SET NULL`) |
| `menu_variant_id` | `BIGINT` | Ya | `NULL` | FK -> `menu_variants.id` (`ON DELETE SET NULL`) |
| `menu_name` | `VARCHAR(255)` | Tidak | — | Snapshot nama menu saat checkout |
| `variant_name` | `VARCHAR(255)` | Ya | `NULL` | Snapshot nama varian saat checkout |
| `unit_price` | `INTEGER` | Tidak | — | Snapshot harga satuan Rupiah (`CHECK >= 0`) |
| `quantity` | `INTEGER` | Tidak | — | Jumlah item (`CHECK > 0`) |
| `line_total` | `INTEGER` | Tidak | — | `unit_price * quantity` (`CHECK >= 0`) |
| `notes` | `VARCHAR(255)` | Ya | `NULL` | Catatan per item (mis. *tanpa seledri*, *sambal pisah*) |
| `addon_batch` | `SMALLINT` | Tidak | `0` | `0` = pesanan awal, `1+` = batch `+ Tambah Pesanan` (`CHECK >= 0`) |
| `created_at`, `updated_at` | `TIMESTAMP` | Ya | — | Managed oleh `#[model]` |

- **Indeks:** `order_items_order_id_addon_batch_index (order_id, addon_batch)`.

---

### 3.7 `order_events`
- **Migrasi:** `2026_12_20_000007_create_order_events_table.rs`
- **Model Rust:** [apps/backend/src/models/order_event.rs](../apps/backend/src/models/order_event.rs) (`OrderEvent`, `ActorType`)
- **Fungsi:** Audit trail append-only untuk seluruh transisi status, tambahan item, ganti metode, webhook terlambat, serta payload JSONB siap diteruskan ke WebSocket Admin dan `n8n [TBD]`.

| Kolom | Tipe SQL | Nullable | Default | Keterangan & Constraint |
| :--- | :--- | :--- | :--- | :--- |
| `id` | `BIGSERIAL` | Tidak | auto | Primary Key |
| `order_id` | `BIGINT` | Tidak | — | FK -> `orders.id` (`ON DELETE CASCADE`) |
| `event_type` | `VARCHAR(255)` | Tidak | — | Contoh: `order_created`, `payment_confirmed`, `status_changed`, `addon_added`, `method_switched`, `late_payment_review`, `expired` |
| `from_status` | `VARCHAR(255)` | Ya | `NULL` | Status sebelum kejadian |
| `to_status` | `VARCHAR(255)` | Ya | `NULL` | Status sesudah kejadian |
| `actor_type` | `VARCHAR` (enum) | Tidak | `'system'` | `'guest'` \| `'member'` \| `'admin'` \| `'webhook'` \| `'system'` |
| `payload` | `JSONB` | Ya | `NULL` | Detail terstruktur (mis. jarak, ongkir, batch tambahan, ID webhook) |
| `created_at` | `TIMESTAMP` | Tidak | `CURRENT_TIMESTAMP` | Waktu kejadian (UTC) |

- **Indeks:** `order_events_order_id_created_at_index (order_id, created_at)`.

---

### 3.8 `order_addons`
- **Migrasi:** `2026_12_20_000009_create_order_addons_table.rs`
- **Model Rust:** [apps/backend/src/models/order_addon.rs](../apps/backend/src/models/order_addon.rs) (`OrderAddon`, `AddonStatus`, `PendingAddonItem`)
- **Fungsi:** Menahan tagihan `+ Tambah Pesanan` pada tiket `pesanan_dibuat` (countdown 10 menit + grace 2 menit via `AwaitAddonPayment`) agar item baru & alert dapur/Reverb tidak masuk sebelum webhook pembayaran tambahan terverifikasi.

| Kolom | Tipe SQL | Nullable | Default | Keterangan & Constraint |
| :--- | :--- | :--- | :--- | :--- |
| `id` | `BIGSERIAL` | Tidak | auto | Primary Key |
| `public_token` | `UUID` | Tidak | — | `UNIQUE`, `UUIDv7` — kunci korelasi webhook pembayaran tambahan |
| `order_id` | `BIGINT` | Tidak | — | FK -> `orders.id` (`ON DELETE CASCADE`) |
| `payment_method` | `VARCHAR` (enum) | Tidak | — | `'qris'` \| `'ewallet'` \| `'va'` (harus sama dengan metode online order induk) |
| `status` | `VARCHAR` (enum) | Tidak | `'pending_payment'` | `'pending_payment'` \| `'paid'` \| `'expired'` \| `'needs_admin_review'` |
| `total_amount` | `INTEGER` | Tidak | — | Total nominal tambahan Rupiah (`CHECK >= 0`) |
| `items_payload` | `JSONB` | Tidak | — | Snapshot `Vec<PendingAddonItem>` yang dipromosikan ke `order_items` saat lunas |
| `payment_provider` | `VARCHAR(255)` | Ya | `NULL` | Nama payment gateway verifikator |
| `payment_reference` | `VARCHAR(255)` | Ya | `NULL` | `INDEX` — ID invoice/referensi eksternal tagihan tambahan |
| `payment_instruction` | `JSONB` | Ya | `NULL` | Migrasi `2026_12_20_000010` — instruksi bayar tagihan tambahan (`PaymentInstruction`) |
| `expires_at` | `TIMESTAMP` | Tidak | — | Akhir countdown 10 menit pembayaran tambahan (UTC) |
| `paid_at` | `TIMESTAMP` | Ya | `NULL` | Timestamp verifikasi lunas (UTC) |
| `addon_batch` | `SMALLINT` | Ya | `NULL` | Diisi nomor batch `1+` saat item dipromosikan ke `order_items` |
| `created_at`, `updated_at` | `TIMESTAMP` | Ya | — | Managed oleh `#[model]` |

- **Indeks:** `order_addons_order_id_status_index (order_id, status)` dan `order_addons_status_expires_at_index (status, expires_at)`.

---

## 4. Tabel Framework Laravel (Bawaan & Rencana)

### Sudah Terpasang (Aktif di PostgreSQL)
- `migrations` — Pencatatan nama file migrasi & batch.
- `sessions` (`0001_01_01_000001_create_sessions_table.rs`) — Sesi login Admin & Member.
- `cache`, `cache_locks` (`0001_01_01_000002_create_cache_table.rs`) — Cache & atomic lock (dipakai rate limiting & cache).
- `jobs`, `failed_jobs`, `job_batches`, `job_batch_jobs` (`0001_01_01_000003_create_jobs_table.rs`) — Queue worker untuk broadcast Reverb, kirim FCM, dan webhook `n8n`.
- `workflow_runs`, `workflow_steps`, `workflow_waits`, `workflow_resumes`, `workflow_attributes` (`2026_12_20_000008_create_workflow_tables.rs`, via `laravel::workflow::tables!()`) — Penyimpanan Durable Workflows `AwaitOrderPayment`, `AwaitAddonPayment`, dan `AwaitDeliverySwitchPayment`.

---

## 5. Daftar Enum & Pemetaan Rust

| Tabel.Kolom | Rust Enum | Nilai String di PostgreSQL |
| :--- | :--- | :--- |
| `menus.category` | `MenuCategory` | `makanan`, `minuman` |
| `orders.fulfillment_method` | `FulfillmentMethod` | `pickup`, `delivery` |
| `orders.queue_kind` | `QueueKind` | `now`, `scheduled_pickup` |
| `orders.payment_method` | `PaymentMethod` | `qris`, `ewallet`, `va`, `cash_on_pickup` |
| `orders.payment_status` | `PaymentStatus` | `unpaid`, `paid`, `expired`, `needs_admin_review`, `cash_on_pickup`, `refunded` |
| `orders.status` | `OrderStatus` | `menunggu_pembayaran`, `pesanan_dibuat`, `memasak`, `proses_pengantaran`, `selesai`, `dibatalkan`, `kedaluwarsa` |
| `order_addons.status` | `AddonStatus` | `pending_payment`, `paid`, `expired`, `needs_admin_review` |
| `order_events.actor_type` | `ActorType` | `guest`, `member`, `admin`, `webhook`, `system` |

---

## 6. Perintah Manajemen Skema

```powershell
cd C:\Users\sixsy\kerso-tandhok\apps\backend

# Membuat migrasi baru (forward-only)
laravel make:migration nama_migrasi

# Menjalankan migrasi yang belum jalan
laravel migrate

# Cek status seluruh migrasi
laravel migrate:status

# Seed baris default settings (idempoten)
laravel db:seed

# Reset total DB lokal saat pengembangan (JANGAN jalankan di produksi)
laravel migrate:fresh --seed
```
