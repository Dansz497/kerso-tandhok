'use client';

import { env } from '@/config/env';
import { QrisCode } from './qris-code';
import type { PaymentInstruction } from './types';
import { qrisImageUrl, snapCheckoutUrl } from './urls';
import { useNow } from './use-now';

export function PaymentInstructions({ instruction, expiresAt, helpUrl }: {
  instruction: PaymentInstruction | null | undefined;
  expiresAt: string;
  helpUrl: string | null;
}) {
  const now = useNow();
  const expires = Date.parse(expiresAt);
  if (!now) return <p role="status">Memeriksa instruksi bayar…</p>;
  if (!Number.isFinite(expires) || now * 1000 >= expires) return null;

  if (instruction?.status !== 'ready') return (
    <div className="stack">
      <p>{instruction?.message || 'Instruksi bayar belum tersedia.'}</p>
      {helpUrl && <div><a className="btn outline" href={helpUrl}>Hubungi Warung</a></div>}
    </div>
  );

  const checkout = snapCheckoutUrl(instruction.checkout_url);
  const qris = qrisImageUrl(instruction.qris_image_url, env.apiUrl);
  const va = instruction.va_number;
  return (
    <div className="stack">
      {checkout && <div><a href={checkout} className="btn primary" target="_blank" rel="noopener noreferrer">Bayar lewat Midtrans</a></div>}
      {(qris || instruction.qris_payload) && (
        <QrisCode key={JSON.stringify([qris, instruction.qris_payload])} imageUrl={qris} payload={instruction.qris_payload} />
      )}
      {va && <div className="notice">Virtual Account {instruction.va_bank} <strong className="number">{va}</strong></div>}
      {!checkout && !qris && !instruction.qris_payload && !va && <p>Instruksi bayar belum tersedia.</p>}
      {instruction.message && <p>{instruction.message}</p>}
    </div>
  );
}
