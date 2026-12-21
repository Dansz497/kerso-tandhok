# Dokumentasi Proyek — Kerso Tandhok

Pusat dokumentasi produk, arsitektur backend, skema database, roadmap pengembangan, dan panduan handover untuk repositori **Kerso Tandhok** (platform pesan online milik 1 cabang warung soto).

> **Acuan Tunggal Agen AI:** Baca [AGENTS.md](../AGENTS.md) dan [apps/backend/AGENTS.md](../apps/backend/AGENTS.md) sebelum mengubah desain, skema, atau kode.

## Daftar Dokumen

| Dokumen | Isi Utama | Untuk Siapa |
| :--- | :--- | :--- |
| [prd.md](prd.md) | Product Requirements Document: visi produk, persona, katalog dinamis, aturan ongkir, alur guest-first, status & aturan ubah/ganti metode, non-goals MVP, dan daftar `[TBD]` | Pemilik warung, PM, desainer, engineer |
| [roadmap.md](roadmap.md) | Roadmap bertahap dari fondasi backend yang sudah berjalan hingga MVP rilis dan Fase 2 (Mobile, Kerso Topup, 3D Mascot) | Semua kolaborator |
| [schema.md](schema.md) | ERD, spesifikasi lengkap 7 tabel domain PostgreSQL 16 + tabel framework Laravel, enum, constraint, indeks, dan pemetaan model Rust | Backend & frontend engineer |
| [backend-workflow.md](backend-workflow.md) | Arsitektur Laravel for Rust, state machine pesanan, sequence diagram alur transaksi & payment countdown, WebSocket khusus Admin (`private-admin.orders`), Durable Workflows, dan rancangan kontrak API JSON | Backend & frontend engineer |
| [handover.md](handover.md) | Status proyek terkini, struktur monorepo, seluruh dependency & versi, panduan setup Windows/Docker, gotcha operasional, dan langkah lanjut prioritas | Developer baru & operasional |
| [deploy-stb-vercel.md](deploy-stb-vercel.md) | Runbook deploy produksi **Opsi A (Hybrid)**: Frontend di Vercel, Backend/Reverb/Queue/PostgreSQL 16 + Cloudflare Tunnel di STB Debian ARM64, dan media di Cloudflare R2 | Pemilik warung & operasional |

## Dokumen Pendukung di Root & Workspace

- [AGENTS.md](../AGENTS.md) — Aturan produk, daftar dependency, dan guardrails repositori.
- [DESIGN.md](../DESIGN.md) — Spesifikasi baseline visual referensi (*Swiggy iOS EatRight*) untuk adaptasi Figma.
- [apps/backend/AGENTS.md](../apps/backend/AGENTS.md) — Konvensi coding, command, dan daftar skill khusus **Laravel for Rust**.
- [brand/index.html](../brand/index.html) — Specimen brand mark SVG (`mark.svg`, `wordmark.svg`, `favicon.svg`).

## Urutan Baca Cepat untuk Kolaborator Baru

1. Mulai dari [prd.md](prd.md) untuk memahami aturan bisnis warung (terutama aturan guest-first, ongkir `Rp4.000/km`, dan lock ganti metode).
2. Lanjut ke [schema.md](schema.md) dan [backend-workflow.md](backend-workflow.md) untuk melihat struktur data dan alur kerja backend.
3. Baca [roadmap.md](roadmap.md) untuk mengetahui posisi pekerjaan saat ini dan prioritas berikutnya.
4. Ikuti [handover.md](handover.md) untuk menyalakan lingkungan lokal dan menjalankan tes.
