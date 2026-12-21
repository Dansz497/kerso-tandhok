'use client';

import { useNow } from '@/features/payments/use-now';

export function Countdown({ expiresAt }: { expiresAt: string }) {
  const now = useNow();
  if (!now) return <span className="number">—:—</span>;
  const seconds = Math.max(0, Math.floor(Date.parse(expiresAt) / 1000) - now);
  if (!seconds) return <span>Waktu bayar habis. Mengecek status.</span>;
  return <span className="number" aria-label="Sisa waktu pembayaran">{String(Math.floor(seconds / 60)).padStart(2, '0')}:{String(seconds % 60).padStart(2, '0')}</span>;
}
