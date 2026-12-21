'use client';

import Link from 'next/link';
import { useEffect, useState } from 'react';
import { routes } from '@/config/routes';
import { memberApi } from '@/di/member-services';
import { statusLabel } from '@/features/orders/labels';
import type { Order } from '@/features/orders/types';
import { dateTime, money } from '@/lib/format';
import { ApiError } from '@/lib/http';

export function MemberHistory({ onSessionExpired }: { onSessionExpired: () => void }) {
  const [orders, setOrders] = useState<Order[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    const controller = new AbortController();
    memberApi.history(controller.signal).then(history => {
      if (!controller.signal.aborted) setOrders(history);
    }).catch(error => {
      if (controller.signal.aborted) return;
      if (error instanceof ApiError && error.status === 401) onSessionExpired();
      else setFailed(true);
    });
    return () => controller.abort();
  }, [attempt, onSessionExpired]);

  return <section className="panel stack" id="riwayat" aria-labelledby="history-heading">
    <h2 id="history-heading">Riwayat Pesanan</h2>
    {failed ? <>
      <p role="alert">Riwayat belum bisa dimuat.</p>
      <button className="btn outline" onClick={() => { setFailed(false); setAttempt(attempt + 1); }}>Coba Lagi</button>
    </> : orders === null ? <p role="status">Memuat riwayat…</p> : !orders.length ? <p>Belum ada pesanan dengan akun ini.</p> : (
      <ul className="m-0 grid list-none gap-3 p-0">
        {orders.map(order => <li className="panel split" key={order.public_token}>
          <div>
            <strong className="number">{order.formatted_ticket ?? 'Belum Bertiket'}</strong>
            <p>{statusLabel(order.status, order.fulfillment_method)} · <span className="number">{money(order.pricing.total_amount)}</span></p>
            {order.created_at && <small className="muted">{dateTime(order.created_at)}</small>}
          </div>
          <Link className="btn outline" href={routes.ticket(order.public_token)}>Lihat Tiket</Link>
        </li>)}
      </ul>
    )}
  </section>;
}
