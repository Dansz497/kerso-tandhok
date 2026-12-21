# Product Requirements Document (PRD) — Kerso Tandhok

- **Versi:** 1.0 (MVP Baseline)
- **Tanggal:** 2026-12-20
- **Status:** Aktif — fondasi skema backend terkunci, desain Figma MVP dapat terus disempurnakan sebelum slicing UI produksi
- **Acuan Utama:** [AGENTS.md](../AGENTS.md), [DESIGN.md](../DESIGN.md)

---

## 1. Ringkasan Eksekutif & Tujuan Bisnis

**Kerso Tandhok** adalah platform pesan online khusus milik **1 cabang warung soto** — bukan marketplace, bukan multi-merchant, bukan multi-cabang, dan tidak menggantikan kasir dine-in.

- **Masalah:** Ketergantungan pada aplikasi e-commerce dan ojek online menimbulkan potongan komisi serta biaya layanan tinggi yang menggerus margin warung.
- **Solusi:** Web/PWA mobile-first milik warung sendiri agar pelanggan dapat memesan langsung dari browser tanpa wajib memasang aplikasi Play Store, dengan pembayaran online langsung dan ongkir transparan.
- **Prinsip UX Utama:** Mayoritas pelanggan kemungkinan kurang terbiasa dengan aplikasi rumit (*gaptek*). Setiap layar wajib memakai tombol besar (`>= 44pt`), bahasa Indonesia lugas, minim langkah, mata uang Rupiah (`Rp`, `tabular-nums`, tanpa desimal), dan bebas istilah teknis.

---

## 2. Pengguna & Peran

| Peran | Akses & Tujuan Utama | Autentikasi |
| :--- | :--- | :--- |
| **Pelanggan Guest (Default)** | Melihat menu, memesan, pilih Antar/Pickup, membayar, memantau status & antrean tiket, tambah pesanan, ganti metode, dan menghubungi admin via WA | Tidak wajib login (tiket aktif disimpan di `localStorage` + link unik UUID) |
| **Pelanggan Member (Opsional)** | Semua kemampuan Guest + klaim promo member & melihat riwayat pesanan | Login ringan via **OTP WhatsApp** atau **Google 1-tap** |
| **Admin Warung (1 Cabang)** | Menerima pesanan real-time via WebSocket, mengubah 4 status pesanan, menangani kasus pengecualian via WA, toggle Buka/Tutup, kelola stok & CRUD menu dinamis | Akun admin (`users.is_admin = true`) |

---

## 3. Ruang Lingkup Produk

### 3.1 Masuk Lingkup MVP (Fase 1)
1. **Katalog Menu Dinamis (Data-Driven):**
   - Dimulai dari 4 menu inti: **Soto** (makanan — varian porsi & catatan opsional seperti *tanpa seledri*, *sambal pisah*), **Kopi** (minuman — Panas/Es), **Teh** (minuman — Panas/Es), dan **Es Jeruk** (minuman), plus paket hemat/varian resmi.
   - Struktur database, API, UI, dan admin wajib dinamis (tidak di-*hardcode* 4 item) agar pemilik bisa menambah, mengubah, atau menonaktifkan menu kapan saja.
   - Tab filter kategori ringkas: `Semua` | `Makanan` | `Minuman`.
   - Label lokal (contoh: `Best Seller`, `Hangat`, `Segar`, `Paket Hemat`).
   - Diskon diberikan melalui varian/paket hemat dan promo member tipis-tipis.
2. **Metode Penerimaan & Aturan Ongkir:**
   - **Antar (Delivery) <= 4 km:** Meminta izin lokasi GPS pelanggan. Ongkir dihitung otomatis proporsional dari 1 koordinat warung (`[TBD]`) sebesar **Rp4.000/km tanpa pembulatan ke atas (`ceil`) dan tanpa minimum 1 km**: `Math.round(jarakMeter / 1000 * 4000)`.
     - Contoh acuan: `10 m = Rp40`, `500 m = Rp2.000`, `1 km = Rp4.000`, `4 km = Rp16.000`.
     - Ongkir digabung dalam satu tagihan pembayaran online (QRIS / e-wallet / VA).
   - **Antar > 4 km (Luar Radius Standar):** Radius standar `4 km` dapat diubah admin di pengaturan. Pesanan di luar radius tidak menjalankan countdown 10 menit dulu; pesanan dialihkan ke kurir pihak ketiga yang ditentukan admin dan dikonfirmasi melalui WhatsApp.
   - **Pickup Sendiri:** Tanpa ongkir, pelanggan dapat mengatur jadwal pengambilan (*Pickup Terjadwal*) dan jumlah pesanan, serta memilih **Bayar di Tempat** (khusus Pickup).
3. **Alur Transaksi Guest-First & Pembayaran Penuh:**
   - Checkout cukup meminta **Nama** dan **No. WhatsApp** (untuk Guest).
   - Pembayaran online menghasilkan status `Menunggu Pembayaran` dengan **hitung mundur 10 menit** (+ *grace period* server `1–2 menit` agar webhook transfer menit akhir tetap tertangkap).
   - Selama `Menunggu Pembayaran`, pesanan **belum masuk antrean dapur dan belum dikirim ke WebSocket Admin** (perlindungan anti-spam).
   - Jika lewat batas waktu + grace period tanpa lunas -> status `Kedaluwarsa`. Jika webhook pembayaran tetap masuk setelah expired -> ditandai `Perlu Cek Admin` (`needs_admin_review = true`).
   - Khusus `Pickup + Bayar di Tempat`: langsung terkonfirmasi masuk `Pesanan Dibuat` dan mendapat nomor tiket.
4. **Ticketing & Estimasi Antrean:**
   - Setiap pesanan yang masuk `Pesanan Dibuat` memperoleh nomor tiket berurutan (format `#001`, opsi reset harian `[TBD]`).
   - Layar status menampilkan **"X orang menunggu"** di depan pesanan pelanggan. Perhitungan **hanya mencakup `Antrean Sekarang` (`queue_kind = now`)**, dipisahkan dari `Pickup Terjadwal` (`queue_kind = scheduled_pickup`) agar estimasi akurat.
   - Pelanggan dapat menyimpan tiket aktif otomatis di `localStorage` dan menyalin/membagikan link unik tiket (`/orders/{public_token}`) ke WhatsApp.
5. **Aturan 1 Pesanan = 1 Metode Bayar, `+ Tambah Pesanan`, & Ganti Metode:**
   - Tidak ada mekanisme selisih harga atau refund parsial online yang rumit.

| Aksi | `Menunggu Pembayaran` | `Pesanan Dibuat` | `Memasak` | `Proses Pengantaran` / `Selesai` |
| :--- | :--- | :--- | :--- | :--- |
| **Tambah / Ubah Pesanan** | Bebas ubah item & hitung ulang total | **`+ Tambah Pesanan`** tetap di tiket sama jika metode online sama (notif `"Tambahan item"` ke Admin WS; opsi batas maks 1× tambah `[TBD]`). Beda metode bayar -> wajib `Buat Pesanan Baru` (tiket baru) | Terkunci — hanya bisa atas persetujuan admin via WA | Terkunci (arahkan ke WA) |
| **Ganti Metode (`Antar` <-> `Pickup`)** | Bebas ganti | Boleh mandiri | Boleh mandiri | **Terkunci mutlak (tidak bisa dinego admin)** |

   - **Ganti `Pickup` -> `Antar`:** Wajib langsung bayar penuh (makanan + ongkir `Rp4.000/km`) dalam 10 menit. Jika gagal/timeout, otomatis kembali ke `Pickup`. Jika jarak `> 4 km`, countdown tidak jalan dulu sebelum admin menetapkan kurir pihak ketiga & ongkir via WA.
   - **Ganti `Antar (lunas)` -> `Pickup`:** Tampilkan peringatan sebelum konfirmasi bahwa ongkir yang sudah dibayar dikembalikan tunai saat pengambilan atau dikonfirmasi admin via WA (`delivery_fee_refund_pending = true`).
6. **Dashboard Admin Ringkas (1 Halaman):**
   - Koneksi WebSocket penuh khusus Admin (`private-admin.orders`), siap diteruskan ke `n8n [TBD]`.
   - Daftar pesanan urut nomor tiket + counter antrean (memisahkan `Antrean Sekarang` vs `Pickup Terjadwal`).
   - Alert `"Tambahan item"`, `Perlu Cek Admin` (late webhook), konfirmasi pesanan `> 4 km`, dan refund ongkir tunai (`Antar -> Pickup`).
   - Kontrol 4 status pesanan (`Pesanan Dibuat` -> `Memasak` -> `Proses Pengantaran` -> `Selesai` / `Dibatalkan`).
   - Toggle **Buka / Tutup warung**, ketersediaan stok, pengaturan warung, serta CRUD menu & varian dinamis.
7. **Kanal Notifikasi Pelanggan:**
   - **FCM (Firebase Cloud Messaging)**, polling ringan/refresh halaman tiket, dan tombol chat **WhatsApp warung** (`[TBD]`). WebSocket penuh **tidak pernah** dibuka ke browser pelanggan.

### 3.2 Di Luar Lingkup MVP (Non-Goals — JANGAN Dibangun di MVP)
- **Kerso Topup:** Hanya tampil pasif sebagai teaser di promo bar atas; alur saldo/top-up ditunda pasca-MVP.
- **3D Design / Mascot 3D Kerso Tandhok:** Gunakan foto/visual 2D bersih hingga transaksi inti stabil.
- **Aplikasi Mobile Native / Flutter APK:** Ditunda ke Fase 2 (`apps/mobile`) agar pelanggan awal tidak terhambat instalasi APK.
- **Fitur Enterprise:** Tidak ada multi-cabang, multi-merchant, kasir dine-in/POS fisik, analytics ERP, atau loyalty poin kompleks.

---

## 4. Cakupan Layar MVP (Referensi Figma)

Artefak desain berada di file Figma `Untitled` (`vvWSee8bJtfSFK9WDs0UtD`, perlu direname ke `Kerso Tandhok`), khususnya **Page `04 · Kerso Tandhok MVP`** dan **Page `05 · Responsive Web & Landing`**:

1. **Home / Daftar Menu:** Hero atmosferik + promo bar atas (`Daftar Member` / teaser `Kerso Topup segera`) + tab `Semua | Makanan | Minuman` + katalog dinamis + status Buka/Tutup + sticky cart bar.
2. **Detail Menu / Varian & Catatan:** Pilihan varian (porsi / Panas-Es / paket hemat) dan catatan pelanggan.
3. **Keranjang & Checkout Guest:** Pilih `Pickup` (jadwal & jumlah / opsi Bayar di Tempat) atau `Antar` (izin lokasi GPS + kalkulasi ongkir otomatis `Rp4.000/km`, maks `4 km`) + input Nama & No. WA.
4. **Pembayaran Penuh:** Layar `Menunggu Pembayaran` dengan countdown 10 menit + pilihan QRIS / e-wallet / VA.
5. **Status & Tiket Pesanan:** Nomor tiket `#XXX`, waiting count *"X orang menunggu"*, stepper 4 tahap, rincian harga & metode, link unik tiket (`localStorage` / salin ke WA), `+ Tambah Pesanan` / `Buat Pesanan Baru`, dan Ganti Metode `Antar <-> Pickup`.
6. **Login Ringan Member & Promo:** OTP WhatsApp / Google 1-tap untuk klaim promo.
7. **Dashboard Admin Desktop/Web:** Indikator `WS CONNECTED`, toggle `BUKA/TUTUP`, alert operasional, papan status/antrean, dan tabel CRUD menu dinamis.
8. **Layar Pesan Penting / Edge Cases:** Status tutup warung, luar radius `> 4 km`, peringatan refund ongkir tunai, dan pembayaran kedaluwarsa.

---

## 5. Persyaratan Non-Fungsional

- **Keamanan & Anti-Spam:** Rate limit pada endpoint checkout/OTP, verifikasi signature webhook payment gateway di sisi server, validasi harga sepenuhnya di server (tidak percaya total dari client), serta otorisasi ketat `user.is_admin` pada endpoint admin & channel WebSocket `private-admin.orders`.
- **Integritas Data Keuangan:** Seluruh nilai Rupiah disimpan sebagai bilangan bulat (`INTEGER`), bukan `FLOAT`, untuk menghindari galat pembulatan. Snapshot `menu_name`, `variant_name`, dan `unit_price` disimpan di `order_items` agar perubahan harga menu di kemudian hari tidak mengubah riwayat order.
- **Performa & Aksesibilitas:** Web mobile-first ringan (target pelanggan dengan koneksi seluler standar), target sentuh minimal `44pt`, kontras teks tinggi di kanvas `#FDFEFE` dan palet brand walnut espresso `#211811` / emerald `#117A5B` / turmeric gold `#E6A117`.

---

## 6. Data Operasional & Keputusan Terbuka `[TBD]`

Seluruh item berikut **dilarang dikarang** dan wajib diisi pemilik warung sebelum rilis produksi:

- [ ] Harga final **Soto**, **Kopi**, **Teh**, **Es Jeruk**, serta varian/paket hemat.
- [ ] Titik koordinat GPS warung (`store_lat`, `store_lng`).
- [ ] Konfirmasi batas radius standar (`4 km`) dan teks jam operasional (`open_hours_text`).
- [ ] Nomor WhatsApp resmi admin warung (`admin_whatsapp`).
- [ ] Provider Payment Gateway final (Midtrans / Xendit / Mayar) & kredensial sandbox/prod.
- [ ] Kredensial Cloudflare R2 (bucket publik + API Token untuk foto menu).
- [ ] Konfigurasi Firebase Cloud Messaging (FCM) & workflow `n8n` (opsional).
- [ ] Foto asli warung & 4 menu inti.
- [ ] Konfirmasi aturan batas `+ Tambah Pesanan` (`max_add_on_count`: maks 1× atau tanpa batas selama `Pesanan Dibuat`) dan reset harian nomor tiket (`daily_ticket_reset`).

---

## 7. Kriteria Penerimaan MVP (Acceptance Criteria)

1. Pelanggan Guest dapat menyelesaikan alur penuh dari buka halaman -> pilih menu -> pilih `Antar` atau `Pickup` -> bayar -> melihat tiket `#XXX` & waiting count tanpa login.
2. Perhitungan ongkir untuk `10 m`, `500 m`, `1.000 m`, dan `4.000 m` menghasilkan persis `Rp40`, `Rp2.000`, `Rp4.000`, dan `Rp16.000`; jarak `> 4.000 m` otomatis masuk alur konfirmasi kurir pihak ketiga via WA tanpa countdown.
3. Pesanan `Menunggu Pembayaran` tidak pernah muncul di antrean dapur maupun WebSocket Admin; timeout 10 menit + grace period otomatis mengubah status menjadi `Kedaluwarsa`, dan webhook terlambat memicu flag `Perlu Cek Admin`.
4. Guest dan Member biasa mendapat `403 Forbidden` saat mencoba berlangganan channel `private-admin.orders`; hanya Admin terautentikasi yang menerima event real-time.
5. Admin dapat menambah menu baru (item ke-5 dst.) beserta variannya dari dashboard dan langsung tampil di halaman pelanggan tanpa deploy ulang kode.
