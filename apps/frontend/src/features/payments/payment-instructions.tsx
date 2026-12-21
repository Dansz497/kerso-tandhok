'use client';

import { env } from '@/config/env';
import { MidtransCheckout } from './midtrans-checkout';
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

  const ready = instruction?.status === 'ready' ? instruction : null;
  const checkout = snapCheckoutUrl(ready?.checkout_url);
  const qris = qrisImageUrl(ready?.qris_image_url, env.apiUrl);
  const payload = ready?.qris_payload;
  const va = ready?.va_number;

  if (!checkout && !qris && !payload && !va) return (
    <div className="stack">
      <div className="notice" role="status">
        <strong>{instruction?.status === 'gateway_unavailable' ? 'Pembayaran online belum tersedia' : 'Instruksi bayar belum tersedia'}</strong>
        {instruction?.message && <p>{instruction.message}</p>}
      </div>
      {helpUrl && <div><a className="btn outline" href={helpUrl}>Hubungi Warung</a></div>}
    </div>
  );

  return (
    <div className="stack">
      {checkout && <MidtransCheckout key={JSON.stringify([checkout, ready?.payment_reference])} url={checkout} expires={expires} helpUrl={helpUrl} />}
      {(qris || payload) && (
        <QrisCode key={JSON.stringify([qris, payload])} imageUrl={qris} payload={payload ?? null} />
      )}
      {va && <div className="notice">Virtual Account {ready?.va_bank} <strong className="number">{va}</strong></div>}
      {ready?.message && <p>{ready.message}</p>}
    </div>
  );
}
