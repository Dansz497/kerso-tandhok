'use client';

import { useRef, useState } from 'react';
import { ordersApi } from '@/di/services';
import { errorMessage } from '@/lib/http';
import { Dialog } from '@/ui/dialog';
import type { Order } from './types';
import styles from './ticket.module.css';

export function TicketCancellation({ token, onUpdate }: { token: string; onUpdate: (order: Order) => void }) {
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const requested = useRef(false);

  async function confirm() {
    if (requested.current) return;
    requested.current = true;
    setBusy(true);
    setError('');

    try {
      const next = await ordersApi.cancel(token);
      setConfirming(false);
      onUpdate(next);
    } catch (problem) {
      const latest = await ordersApi.get(token).catch(() => null);
      if (latest && latest.actions.can_cancel !== true) {
        onUpdate(latest);
      } else {
        setError(errorMessage(problem, 'Pembatalan belum bisa dipastikan. Periksa status pesanan sebelum mencoba lagi.'));
      }
    } finally {
      requested.current = false;
      setBusy(false);
    }
  }

  return (
    <>
      <button type="button" className="btn outline" disabled={busy} onClick={() => {
        setError('');
        setConfirming(true);
      }}>Batalkan Pesanan</button>
      {confirming && (
        <Dialog title="Batalkan Pesanan" onClose={() => setConfirming(false)} dismissDisabled={busy}>
          <div className="stack">
            <p>Yakin ingin membatalkan pesanan ini?</p>
            {error && <p className="notice" data-tone="error" role="alert">{error}</p>}
            <div>
              <button type="button" className={`btn ${styles.cancelConfirm}`} disabled={busy} onClick={confirm}>
                {busy ? 'Membatalkan Pesanan…' : 'Ya, Batalkan Pesanan'}
              </button>
            </div>
          </div>
        </Dialog>
      )}
    </>
  );
}
