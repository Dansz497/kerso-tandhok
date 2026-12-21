# AGENTS.md — Kerso Tandhok

Dokumen acuan tunggal (*source of truth*) untuk seluruh agen AI dan kolaborator pada repositori **Kerso Tandhok**. Baca dokumen ini sebelum mengubah desain Figma, `DESIGN.md`, atau kode aplikasi.

---

## 1. Visi Produk & Konteks Bisnis

- **Nama Brand:** Kerso Tandhok
- **Produk:** Platform pesan online milik **1 cabang warung soto** (bukan marketplace, bukan multi-merchant, bukan multi-cabang).
- **Tujuan Bisnis:** Memungkinkan pelanggan memesan langsung untuk menghindari potongan komisi/pajak platform e-commerce dan ojek online yang tinggi.
- **Prinsip Utama UX:** Mayoritas pelanggan kemungkinan kurang akrab dengan aplikasi rumit (*gaptek*). **Buat alur sesederhana mungkin** — tombol besar dan jelas, copy Bahasa Indonesia lugas, minim langkah, tanpa istilah teknis.
- **Bahasa & Mata Uang:** Bahasa Indonesia, Rupiah (`Rp`, format `tabular-nums`, tanpa desimal).

---

## 2. Katalog Menu (Awal 4 Item — Dinamis & Mudah Ditambah)

Katalog **MVP awal** berisi 4 menu inti berikut (plus paket hemat/varian resmi). **Struktur katalog, UI, dan admin wajib dibuat dinamis (data-driven)** — jangan *hardcode* batas 4 item agar pemilik mudah menambah menu baru di masa depan.

1. **Soto** (makanan) — varian minimal: porsi / catatan opsional (mis. tanpa seledri, sambal pisah).
2. **Kopi** (minuman) — varian minimal: Panas / Es.
3. **Teh** (minuman) — varian minimal: Panas / Es.
4. **Es Jeruk** (minuman).

- **Menu Tambahan:** Mungkin bertambah di masa depan (`[TBD]`). Jangan mengarang menu fiktif sebelum pemilik menambahkannya.
- **Diskon / Potongan Harga:** Diberikan melalui **varian/paket hemat** (mis. paket Soto + Minum) dan promo tipis-tipis.
- **Harga & Foto Asli:** `[TBD]` — jangan mengarang angka harga final sebelum pemilik mengisi.

---

## 3. Metode Penerimaan & Aturan Ongkir

Platform ini **khusus pesan online** (tidak menggantikan kasir dine-in).

| Metode | Aturan Utama |
| :--- | :--- |
| **Antar (Delivery)** | Meminta **izin lokasi** pelanggan. Ongkir dihitung otomatis proporsional per jarak dari 1 titik koordinat warung (`[TBD]`): **Rp4.000/km tanpa pembulatan ke atas (`ceil`)** — khusus pembayaran online, dihitung sampai satuan rupiah bulat (`Math.round(jarakMeter / 1000 * 4000)`, tanpa minimum 1 km). Contoh: `10 m` = `Rp40`, `500 m` = `Rp2.000`, `1 km` = `Rp4.000`. Ongkir digabung langsung dengan total makanan dalam satu tagihan e-wallet/bank/QRIS. |
| **Antar > 4 km** | Batas radius standar otomatis **4 km** (dapat dikonfigurasi admin `[TBD]`). Pesanan di luar 4 km dialihkan ke kurir pihak ketiga yang **ditentukan oleh admin** (dikonfirmasi via WhatsApp). |
| **Pickup Sendiri** | Tanpa ongkir. Keunggulan: pelanggan dapat mengatur **jadwal pengambilan** dan **jumlah pesanan**. |

---

## 4. Alur Pengguna Utama (Guest-First & Anti-Spam)

### 4.1 Akses Guest vs Akun Terdaftar
- **Guest (default):** Bisa langsung membuka aplikasi, memilih menu, menentukan metode Antar/Pickup, checkout, bayar, memantau pesanan, ubah pesanan, ganti metode, dan chat WhatsApp **tanpa wajib daftar/login**.
- **Akun Terdaftar (khusus klaim promo & riwayat):** Login ringan menggunakan **OTP WhatsApp** atau **Google 1-tap**. Fitur promo hanya bisa diklaim pengguna yang sudah daftar.
- **Anti-Spam Bot:** **WebSocket full hanya dibuka ke sisi Admin** (bukan ke browser pelanggan), dan event hanya dikirim untuk **pesanan valid yang sudah terbuat/lunas** agar bisa diteruskan ke **n8n `[TBD]`**. Tambahkan pembatasan dasar (*rate limit* / proteksi form) saat implementasi backend.

### 4.2 Urutan Alur Transaksi Inti (MVP)
```text
Buka Aplikasi (Guest langsung bisa pesan)
  → Pesan Menu (pilih item, tampil harga awal)
  → Pilih Metode: Pickup (jadwal ambil / Bayar di Tempat) atau Antar (izin lokasi + ongkir Rp4.000/km)
  → Bayar Full (hitung mundur 10 menit — status: "Menunggu Pembayaran", belum masuk dapur/antrean)
      └── Khusus Pickup + Bayar di Tempat: langsung terkonfirmasi masuk "Pesanan Dibuat"
  → Lunas / Terkonfirmasi → Masuk WebSocket Admin (+ otomasi n8n [TBD]) & Terbit Tiket (#XXX)
      ├── Halaman Status Pesanan: nomor tiket, "X orang menunggu", harga, metode penerima, tombol WA
      ├── Simpan tiket aktif di localStorage + link unik tiket (bisa dikirim/disalin ke WA)
      ├── Saat "Pesanan Dibuat": tombol "+ Tambah Pesanan" (tetap di tiket sama jika metode online sama)
      ├── Beda metode bayar (mis. sudah QRIS lalu mau tunai) → wajib "Buat Pesanan Baru"
      └── Ganti metode Antar ↔ Pickup: boleh sebelum "Proses Pengantaran" (terkunci mutlak sesudahnya)
```

### 4.3 Status Pesanan, Ticketing Antrean & Aturan Perubahan

**Urutan Status Pesanan:**
0. **`Menunggu Pembayaran`** — tagihan dibuat dengan **hitung mundur 10 menit** (beri *grace period* server `1–2 menit` agar webhook transfer menit akhir tetap tertangkap). **Belum masuk antrean dapur / WebSocket Admin.** Jika lewat batas waktu → otomatis **`Kedaluwarsa`** (atau **`Perlu Cek Admin`** bila pembayaran tetap masuk setelah expired).
1. **`Pesanan Dibuat`** — pesanan sudah lunas (atau terkonfirmasi `Pickup + Bayar di Tempat`), nomor tiket diterbitkan, masuk antrean dapur & WebSocket Admin.
2. **`Memasak`** — pesanan sedang dimasak di dapur.
3. **`Proses Pengantaran`** *(untuk Pickup: Siap Diambil)* — pesanan sudah keluar untuk diantar / siap diserahkan.
4. **`Selesai`** — pesanan diterima pelanggan (status akhir opsional: **`Dibatalkan`** / **`Kedaluwarsa`**).

**Ticketing & Posisi Antrean:**
- Setiap pesanan berstatus `Pesanan Dibuat` otomatis mendapat **nomor tiket / antrean** (contoh format `#001`, reset harian `[TBD]`).
- Di layar tracking, tampilkan **jumlah orang/pesanan yang menunggu di depan** sebelum pesanan pelanggan dibuat (hanya menghitung **Antrean Sekarang** — **pisahkan** dari **Pickup Terjadwal** agar estimasi tidak kacau).

**Aturan Tambah Pesanan & Anti-Campur Metode (Tanpa Balik Antri untuk Online Sama):**
- **1 pesanan = 1 metode pembayaran.** Tidak ada sistem selisih naik/turun atau refund parsial yang rumit.
- **Tetap di tiket yang sama (tanpa balik antri):** Selama status masih **`Pesanan Dibuat`** dan memakai **metode pembayaran online yang sama** (QRIS / e-wallet), pelanggan boleh klik **`+ Tambah Pesanan`**, menambah menu, dan membayar tambahan (countdown 10 menit). Sistem mengirim notifikasi **`"Tambahan item"`** ke WebSocket Admin (opsional batas maks **1× tambah** per tiket agar tidak menyela antrean lain `[TBD]`).
- **Beda metode bayar:** Jika pesanan awal sudah dibayar QRIS/online lalu pelanggan ingin pesan lagi pakai **tunai** (atau sebaliknya), pelanggan **wajib membuat pesanan baru** dengan nomor tiket baru. UI cukup menampilkan tombol **`Buat Pesanan Baru`** dengan kalimat sederhana.

**Aturan Ubah / Ganti Metode (`Antar` ↔ `Pickup`) — Berbeda Batasnya!**

| Aksi | `Menunggu Pembayaran` | `Pesanan Dibuat` | `Memasak` | `Proses Pengantaran` / `Selesai` |
| :--- | :--- | :--- | :--- | :--- |
| **Tambah / Ubah Pesanan** | Bebas ubah item & hitung ulang total | **`+ Tambah Pesanan`** tetap di tiket sama jika metode online sama (notif admin); beda metode = tiket baru | Terkunci — **kecuali disetujui admin via WA** | Terkunci (arahkan ke WA) |
| **Ganti Metode** (`Antar` ↔ `Pickup`) | Bebas ganti | Boleh mandiri (lihat aturan uang di bawah) | Boleh mandiri (lihat aturan uang di bawah) | **Terkunci mutlak (tidak bisa dinego admin)** |

- **Ganti `Pickup` → `Antar`:** Wajib langsung **bayar penuh (makanan + ongkir `Rp4.000/km`) dalam 10 menit**. Jika lewat 10 menit tidak dibayar → **otomatis kembali ke `Pickup`**. Jika jarak **> 4 km**, countdown tidak berjalan dulu sampai admin menetapkan kurir pihak ke-3 & ongkir via WA.
- **Ganti `Antar` (sudah lunas + ongkir) → `Pickup`:** Tampilkan peringatan sebelum konfirmasi bahwa **ongkir yang sudah dibayar dikembalikan tunai saat pengambilan / dikonfirmasi admin via WA**.

### 4.4 Notifikasi, WebSocket Admin & Otomasi
- **Payment Gateway:** **Midtrans** *(dipilih pemilik 2026-12-20; mulai dari Sandbox Snap Redirect `[REQ-004]`, kredensial `[TBD]`)* — wajib mendukung QRIS, e-wallet, dan VA; webhook memverifikasi status bayar di sisi server (Server Key hanya di backend).
- **Bayar di Tempat:** Hanya tersedia untuk opsi **Pickup**.
- **WebSocket (Full Khusus Admin):** Koneksi WebSocket penuh **hanya untuk dashboard admin** menerima request pesanan baru/perubahan secara real-time, sekaligus siap disambungkan ke **n8n `[TBD]`** untuk otomasi notifikasi/alur operasional.
- **Update ke Pelanggan:** Menggunakan **FCM (Firebase Cloud Messaging)**, polling ringan/refresh halaman tiket, dan **WhatsApp warung** (kanal pesan/konfirmasi langsung untuk pelanggan gaptek, nomor WA `[TBD]`).

---

## 5. Dashboard Admin (1 Cabang — Ringkas)

Cukup **1 halaman admin sederhana** tanpa analytics/ERP kompleks:
- Terima & ubah status pesanan (`Pesanan Dibuat` → `Memasak` → `Proses Pengantaran` → `Selesai` / `Dibatalkan`) lengkap dengan **nomor tiket antrean**, pemisahan **Antrean Sekarang** vs **Pickup Terjadwal**, serta alert **`"Tambahan item"`** & **`Perlu Cek Admin`** (webhook terlambat pasca-countdown 10 menit).
- Tangani konfirmasi pesanan di luar radius **> 4 km** (kurir pihak ke-3), persetujuan pengecualian **ubah pesanan saat status `Memasak`** via WA, serta pengembalian ongkir tunai/WA bila pelanggan ganti `Antar (lunas) → Pickup` (**ganti metode tetap terkunci mutlak saat `Proses Pengantaran`**).
- Menerima request pesanan masuk secara real-time melalui **WebSocket khusus Admin** (siap diintegrasikan ke **n8n `[TBD]`**).
- Toggle **Buka / Tutup warung**, ketersediaan stok, serta **CRUD menu dinamis** (tambah/edit/nonaktifkan item, kategori `Makanan`/`Minuman`, varian & harga — tidak di-*hardcode* hanya 4 menu).

---

## 6. Strategi Desain & Adaptasi `DESIGN.md`

- **Urutan Eksekusi (Wajib):** **Selesaikan seluruh desain Figma (rebrand, semua screen alur MVP, & prototype) terlebih dahulu** sebelum menulis kode produksi.
- **Baseline Referensi Saat Ini:**
  - [DESIGN.md](DESIGN.md) dan file Figma `Untitled` (`vvWSee8bJtfSFK9WDs0UtD`) saat ini masih menyimpan spesifikasi mentah referensi **Swiggy iOS — EatRight** (`₹`, English, `15-30 GRAM`, Paneer Paratha/Sandwich) sebagai fondasi struktur & komponen.
  - **Adaptasi ke Kerso Tandhok (Tahap Berikutnya di Figma):**
    - Pertahankan **arsitektur dual-polarity** dari EatRight (hero atmosferik + promo strip atas + kanvas putih `#FDFEFE` bersih + kartu foto `1:1` borderless + tombol `TAMBAH` emerald + bottom bar).
    - Ubah **filter gram protein** menjadi tab ringkas: **`Semua` | `Makanan` | `Minuman`**.
    - Ganti **badge protein/Veg/Non-Veg** menjadi label lokal yang relevan (mis. **`Best Seller`**, **`Hangat`**, **`Segar`**, **`Paket Hemat`**).
    - Ubah copy & mata uang ke **Bahasa Indonesia & `Rp`**.
    - Tempatkan info promo tipis-tipis dan teaser **`Kerso Topup (Segera)`** **hanya di promo bar atas** agar tidak merusak kesederhanaan alur pesan soto.
    - Buat ukuran teks, tombol `TAMBAH`, dan target sentuh (`≥ 44pt`) nyaman untuk pelanggan gaptek.
- **Aturan Kerja Figma:**
  - Gunakan `figma-cli` / `figma-ds-cli` (CDP port `9222` + daemon port `3456`) yang terhubung ke Figma Desktop.
  - Verifikasi setiap perubahan visual di Figma lewat screenshot (`figma-cli verify`) sebelum menyatakan selesai.
  - Manfaatkan **Variables**, **Styles**, dan **Component Instances** (hindari detach komponen tanpa alasan).

---

## 7. Target Platform & Roadmap

### MVP (Fase 1 — Fokus Saat Ini)
- **Bentuk Rilis:** **PWA / web mobile-first** (pelanggan bisa langsung pesan dari browser tanpa wajib install di Play Store, sekaligus mendukung izin lokasi & FCM).
- **Struktur Monorepo & Pembagian Agen (`apps/`):**
  - `apps/backend` — **Laravel for Rust** (`0.4`, aktif — dimiliki **Antigravity / Backend**). Fase 1 MVP (M1.1–M1.5), Docker PostgreSQL 16, 14 migrasi, 8 model Rust + `PaymentInstruction`, Durable Workflows, CLI `admin:create`, dan channel WebSocket Admin `private-admin.orders` sudah terpasang & lulus tes (`28/28`). Baca juga [apps/backend/AGENTS.md](apps/backend/AGENTS.md) sebelum mengubah kode Rust.
  - `apps/frontend` — PWA / Web mobile-first & Admin (`Next.js + TypeScript`, aktif — dimiliki **Codex / Frontend**), sudah tersambung ke backend lokal & Reverb `:8080`.
  - `apps/mobile` — Aplikasi mobile (Fase 2, belum diinisialisasi).
  - **Kanal Sinkronisasi Agen:** Seluruh kontrak API, status endpoint (`READY`/`PLANNED`), changelog backend, dan request/blocker frontend dikomunikasikan lewat [docs/handover.md](docs/handover.md) (acuan detail: [docs/prd.md](docs/prd.md), [docs/schema.md](docs/schema.md), [docs/backend-workflow.md](docs/backend-workflow.md), [docs/roadmap.md](docs/roadmap.md)).
- **Arsitektur & Dependency Backend (`apps/backend`):**
  - **Toolchain & Runtime (Windows Dev):**
    - Rust: `rustup` `1.29.3`, `rustc` `1.100.1` (`rust-version = "1.99"`, edition `2024`, target `x86_64-pc-windows-msvc`).
    - C++ Linker: Microsoft Visual Studio 2022 Build Tools (`17.14.47`, workload `VCTools`).
    - Laravel CLI: `laravel-cli` `0.5.5` di `~/.laravel/bin/laravel.exe` *(pastikan `~/.laravel/bin` mendahului Laravel Herd PHP `laravel.bat` di `PATH`)*.
    - Node.js & Git: `node` `v24.22.3` (`engines`: `^22.18.0 || ^24.11.0 || >=26.0.0`), `npm` / `pnpm`, `git` `2.53.0`.
    - Database Lokal: Docker Desktop (Engine `29.9.2`), image `postgres:16-alpine` lewat `apps/backend/docker-compose.yml` (project terisolasi `name: kerso-tandhok`, container `kerso-tandhok-postgres`, port `5432`, DB `kerso_tandhok`).
  - **Rust Crates (`apps/backend/Cargo.toml`):**
    - `laravel-rust = "0.4"` — Cargo features aktif: `database-postgres`, `redis`, `sqs`, `reverb` (WebSocket khusus Admin), `s3` (Cloudflare R2 S3-compatible).
    - `hex = "0.4"`, `hmac = "0.13"`, `mimalloc = "0.1"`, `serde = "1"` (`derive`), `serde_json = "1"`, `sha2 = "0.11"`, `thiserror = "2"`, `tokio = "1"` (`fs`, `io-util`, `macros`), `tracing = "0.1"`.
  - **Node / Asset Tooling bawaan (`apps/backend/package.json`):**
    - Runtime/UI: `@inertiajs/react ^3.11.0`, `@inertiajs/vite ^3.11.0`, `react ^19.3.0`, `react-dom ^19.3.0`, `tailwindcss ^4.3.3`, `@tailwindcss/vite ^4.3.3`, `@vitejs/plugin-react ^6.1.1`, `typescript ^5.9.3`, `vite` (`npm:@voidzero-dev/vite-plus-core@8.3.8001`), `@types/react ^19.3.0`, `@types/react-dom ^19.3.0`.
    - Dev tooling: `vite-plus ^1.8.0`, `laravel-vite-plugin ^3.2.0`, `concurrently ^10.0.6`, `nodemon 3.1.11`, `@types/node ^22.13.5`.
  - **Storage Media:** Dev lokal memakai `FILESYSTEM_DISK=local` (tanpa perlu setup cloud dulu). Produksi/staging memakai **Cloudflare R2** (setup manual bucket + R2 API Token di Cloudflare Dashboard) lewat driver `s3` (`AWS_ENDPOINT`, `AWS_URL`, `AWS_BUCKET`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_DEFAULT_REGION=auto`).
- **Cakupan Screen Figma MVP yang Harus Disiapkan:**
  1. Home / Daftar Menu (hero + promo bar + filter `Semua/Makanan/Minuman` + 4 menu + paket hemat + toggle/status buka-tutup).
  2. Sheet Detail Menu / Varian & Catatan (Soto porsi/catatan, Kopi & Teh Panas/Es).
  3. Keranjang, Pilih Metode (`Pickup` + jadwal & jumlah / opsi Bayar di Tempat; atau `Antar` + izin lokasi & ongkir proporsional Rp4.000/km tanpa `ceil`, maks 4 km) & Info Pemesan Guest (Nama + No. WA).
  4. Pembayaran Full (`Menunggu Pembayaran` dengan **countdown 10 menit** + QRIS / e-wallet / VA; belum masuk antrean dapur/WebSocket Admin sebelum lunas; `Pickup + Bayar di Tempat` langsung masuk `Pesanan Dibuat`).
  5. Halaman Status & Tiket Pesanan (nomor tiket `#XXX` + waiting count *"X orang menunggu"* [terpisah dari Pickup Terjadwal] + stepper `Pesanan Dibuat`→`Memasak`→`Proses Pengantaran`→`Selesai` + harga & metode penerima + link unik `localStorage`/WA + tombol `+ Tambah Pesanan` saat `Pesanan Dibuat` [tetap di tiket sama jika metode online sama; beda metode = `Buat Pesanan Baru`] + Ganti Metode `Antar↔Pickup` [lock mutlak saat `Proses Pengantaran`; `Pickup→Antar` wajib bayar full + ongkir 10 menit]).
  6. Login Ringan Promo (OTP WhatsApp / Google 1-tap) & klaim promo.
  7. Admin Sederhana (daftar order urut nomor tiket + counter antrean, update 4 status, toggle buka/tutup, stok & tambah/edit menu dinamis).

### Roadmap (Segera / *Soon* — JANGAN Dibangun di MVP)
- **Kerso Topup:** Hanya tampil sebagai teaser tipis di promo bar atas; jangan bangun alur top-up/saldo di MVP.
- **3D Design / Mascot 3D Kerso Tandhok:** Gunakan visual 2D/foto bersih dulu sampai alur transaksi inti berjalan stabil.

---

## 8. Data Operasional `[TBD]` (Jangan Dikarang)

Daftar data yang harus diisi pemilik sebelum rilis produksi:
- [ ] Harga final **Soto**, **Kopi**, **Teh**, **Es Jeruk**, dan paket hemat/varian.
- [ ] Titik koordinat GPS cabang warung (acuan hitung radius km).
- [ ] Batas radius standar (saat ini acuan awal `4 km`) dan jam operasional buka/tutup.
- [ ] Nomor WhatsApp resmi admin warung.
- [x] Pilihan Payment Gateway final: **Midtrans** (dipilih 2026-12-20) — [ ] kredensial Sandbox/Prod (`MIDTRANS_SERVER_KEY` dll.) via `.env` & implementasi adapter `[REQ-004]`.
- [ ] Kredensial Google OAuth (`GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`) & gateway OTP WhatsApp (saat ini OTP via log lokal).
- [ ] Kredensial **Cloudflare R2** (bucket publik + R2 API Token untuk `AWS_*` di `.env` staging/produksi; lokal tetap memakai `FILESYSTEM_DISK=local`).
- [ ] Konfigurasi proyek Firebase (FCM) dan workflow **n8n `[TBD]`** (jika dipakai untuk otomasi admin/WA).
- [x] Tech stack & fondasi skema backend (`apps/backend` — Laravel for Rust `0.4` + Docker PostgreSQL 16).
- [ ] Foto asli warung & 4 menu (menggantikan foto referensi sementara).

---

## 9. Guardrails untuk Agen AI

- **Jangan overbuild:** Ini aplikasi 1 warung dengan katalog dinamis (awal 4 menu). Jangan menambah sistem multi-tenant, loyalty poin kompleks, keranjang lintas toko, atau backend rumit yang tidak diminta.
- **Jangan *hardcode* jumlah menu:** Simpan menu/varian/stok secara dinamis agar menu baru mudah ditambah dari admin tanpa ubah kode atau pecah layout (`Semua | Makanan | Minuman`).
- **Jangan memaksa login:** Alur guest harus tetap bisa memesan sampai bayar & tracking; login hanya untuk promo/riwayat.
- **WebSocket khusus Admin & hanya untuk order valid/lunas:** Jangan membuka WebSocket di sisi pengunjung/pelanggan dan jangan memasukkan order `Menunggu Pembayaran` ke antrean dapur; alirkan pesanan valid ke WebSocket Admin (+ opsi integrasi `n8n [TBD]`).
- **Pembayaran jelas tanpa refund parsial rumit:** Pegang aturan 1 pesanan = 1 metode bayar dengan **countdown 10 menit** (+ *grace period* `1–2 menit`). Tambah item saat `Pesanan Dibuat` tetap di tiket sama hanya untuk metode online sama (notif `"Tambahan item"` ke admin); beda metode wajib pesanan baru.
- **Jangan mengarang data bisnis:** Gunakan penanda `[TBD]` untuk harga, nomor WA, koordinat, jam buka, dan kredensial API.
- **Jaga kesederhanaan UI:** Jika sebuah elemen tidak membantu pelanggan gaptek memesan Soto/Kopi/Teh/Es Jeruk lebih cepat, buang atau pindahkan ke luar alur utama.
- **Sinkron dengan Figma & skema backend:** Skema backend di `apps/backend` sudah dimulai mengikuti aturan `AGENTS.md` sementara desain Figma MVP masih bisa berkembang; jangan mulai slicing UI produksi sebelum layar Figma terkait disetujui pengguna.
