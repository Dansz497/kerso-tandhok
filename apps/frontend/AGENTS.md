<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may all differ from your training data. Read the relevant guide in `node_modules/next/dist/docs/` (resolved from this file's directory; in monorepos the `next` package may not be visible from the repo root) before writing any code. Heed deprecation notices.

This block is written and re-added by `next dev` — verify at `node_modules/next/dist/server/lib/generate-agent-files.js`. Removing it from a diff only re-creates the uncommitted change; committing it with your work keeps the tree clean.

<!-- END:nextjs-agent-rules -->

<!-- BEGIN:nextjs-agent-upgrade -->

## Next.js upgrade reminders

Upgrade reminders emitted by this project's installed Next.js CLI during `next dev` or `next build` are part of the `experimental.agentUpgrade` workflow. Follow these reminders' instructions while respecting user instructions declining upgrades.

<!-- END:nextjs-agent-upgrade -->

## Struktur frontend Kerso Tandhok

- `src/app` mengatur route, layout, dan pengambilan data awal. Simpan UI dan logika fitur di `src/features`.
- `src/config` menyimpan URL dan konfigurasi publik. `src/di` merakit klien API. Akses sesi admin melalui `admin-services`.
- `src/ui` berisi komponen bersama. Gunakan utility Tailwind untuk gaya sederhana dan `@apply` di CSS Modules untuk tata letak fitur. Simpan token visual di `src/app/globals.css`.
- Ikuti kontrak API di `docs/handover.md` pada root monorepo. Catat kebutuhan backend di inbox yang sama.
- Gunakan skill Next.js dan React yang relevan dari `.agents/skills` sebelum mengubah fitur.
