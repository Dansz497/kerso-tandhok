'use client';

import { useEffect, useRef, useState } from 'react';
import Link from 'next/link';
import { routes } from '@/config/routes';
import { ordersApi } from '@/di/services';
import { whatsapp } from '@/lib/format';
import { Dialog } from '@/ui/dialog';
import { TicketAddon } from './ticket-addon';
import { TicketCancellation } from './ticket-cancellation';
import { PaymentStatus } from './payment-status';
import { TicketItems, TicketProgress, TicketSummary } from './ticket-details';
import { saveTicket } from './ticket-storage';
import { TicketSwitch } from './ticket-switch';
import type { Order } from './types';
import styles from './ticket.module.css';

export function Ticket({ initial, phone }: { initial: Order; phone: string | null }) {
  const [order, setOrder] = useState(initial);
  const [panel, setPanel] = useState<'addon' | 'switch' | null>(null);
  const [message, setMessage] = useState('');
  const [offline, setOffline] = useState(false);
  const revision = useRef(0);
  const token = initial.public_token;
  const stopped = order.status === 'selesai' || order.status === 'dibatalkan';
  const chat = whatsapp(phone, `Halo, saya perlu bantuan untuk pesanan ${order.formatted_ticket ?? 'ini'}.`);

  useEffect(() => { saveTicket(token); }, [token]);
  useEffect(() => {
    if (stopped) return;
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout>;
    let checking = false;
    async function poll() {
      if (document.hidden || checking) return;
      clearTimeout(timer);
      checking = true;
      const requestRevision = revision.current;
      try {
        const next = await ordersApi.get(token, controller.signal);
        if (controller.signal.aborted || revision.current !== requestRevision) return;
        setOrder(next);
        setOffline(false);
      } catch { if (!controller.signal.aborted && revision.current === requestRevision) setOffline(true); }
      finally {
        checking = false;
        if (!controller.signal.aborted) timer = setTimeout(poll, 10000);
      }
    }
    timer = setTimeout(poll, 10000);
    document.addEventListener('visibilitychange', poll);
    return () => {
      document.removeEventListener('visibilitychange', poll);
      controller.abort();
      clearTimeout(timer);
    };
  }, [stopped, token]);

  function update(next: Order) {
    revision.current += 1;
    setOrder(next);
    setOffline(false);
    setPanel(null);
  }

  async function copy() {
    try { await navigator.clipboard.writeText(window.location.href); setMessage('Tautan tiket tersalin.'); }
    catch { setMessage('Salin tautan dari alamat halaman ini.'); }
  }

  return (
    <div className={`stack ${styles.ticket}`}>
      <TicketSummary order={order}><button className="btn dark" onClick={copy}>Salin Tautan Tiket</button></TicketSummary>
      <div className="stack">
        {message && <p role="status">{message}</p>}
        {offline && <p className="notice" role="status">Status terbaru belum bisa dimuat. Halaman akan mencoba lagi.</p>}
        <PaymentStatus order={order} helpUrl={chat} />
        <TicketProgress order={order} />
        <TicketItems order={order} />
        <div className="row">
          {order.actions.can_add_items_same_ticket && <button className="btn outline" onClick={() => setPanel('addon')}>+ Tambah Pesanan</button>}
          {order.actions.can_switch_fulfillment_method && <button className="btn outline" onClick={() => setPanel('switch')}>Ganti Metode</button>}
          {order.actions.can_cancel === true && <TicketCancellation token={token} onUpdate={update} />}
          <Link className="btn ghost" href={routes.menu}>Buat Pesanan Baru</Link>
          {chat && <a href={chat} className="btn primary">Chat WhatsApp</a>}
        </div>
      </div>
      {panel === 'addon' && <Dialog title="Tambah Pesanan" onClose={() => setPanel(null)}><TicketAddon order={order} onUpdate={update} /></Dialog>}
      {panel === 'switch' && <Dialog title="Ganti Cara Terima" onClose={() => setPanel(null)}><TicketSwitch order={order} phone={phone} onUpdate={update} /></Dialog>}
    </div>
  );
}
