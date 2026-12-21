import { statusLabel, fulfillmentLabel, payments } from './labels';
import { dateTime, money } from '@/lib/format';
import type { Order, OrderStatus } from './types';
import styles from './ticket.module.css';

const timeline: OrderStatus[] = ['pesanan_dibuat', 'memasak', 'proses_pengantaran', 'selesai'];
const addonStatus = { pending_payment: 'Menunggu pembayaran', paid: 'Lunas', expired: 'Kedaluwarsa', needs_admin_review: 'Perlu cek admin' };

export function TicketSummary({ order, children }: { order: Order; children: React.ReactNode }) {
  return (
    <section className={`${styles.hero} stack`} aria-label="Status pesanan">
      <div className="split"><p>Status Pesanan Kamu</p>{children}</div>
      <h1 className="number">{order.formatted_ticket ?? statusLabel(order.status, order.fulfillment_method)}</h1>
      {order.formatted_ticket && <strong>{statusLabel(order.status, order.fulfillment_method)}</strong>}
      {order.waiting_count !== null && <p className={styles.waiting}>{order.waiting_count === 0 ? 'Tidak ada pesanan di depan Anda' : `${order.waiting_count} pesanan di depan Anda`}</p>}
      {order.scheduled_pickup_at && <p>Jadwal ambil {dateTime(order.scheduled_pickup_at)}</p>}
      <small>{fulfillmentLabel[order.fulfillment_method]} · {payments[order.payment.method]} · <span className="number">{money(order.pricing.total_amount)}</span></small>
    </section>
  );
}

export function TicketProgress({ order }: { order: Order }) {
  const current = timeline.indexOf(order.status);
  if (current === -1) return null;
  return (
    <section className="panel stack">
      <h2>Progres Pesanan</h2>
      <ol className={styles.timeline}>
        {timeline.map((step, i) => <li key={step} data-done={i <= current} aria-current={i === current ? 'step' : undefined}>
          <span aria-hidden>{i < current ? '✓' : i + 1}</span>{statusLabel(step, order.fulfillment_method)}
        </li>)}
      </ol>
    </section>
  );
}

export function TicketItems({ order }: { order: Order }) {
  return (
    <section className="panel stack">
      <h2>Rincian Pesanan</h2>
      <ul className={styles.items}>
        {order.items.map(item => <li key={item.id} className="split">
          <div><strong>{item.quantity} × {item.menu_name}</strong>{item.variant_name && <small>{item.variant_name}</small>}{item.notes && <small>{item.notes}</small>}</div>
          <span className="number">{money(item.line_total)}</span>
        </li>)}
      </ul>
      <div className="split"><strong>Total</strong><strong className="number">{money(order.pricing.total_amount)}</strong></div>
      {order.addons.length > 0 && <div className="stack">
        <h3>Riwayat Tambahan</h3>
        {order.addons.map(addon => <div key={addon.public_token} className="split"><span>{addonStatus[addon.status]}</span><span className="number">{money(addon.total_amount)}</span></div>)}
      </div>}
    </section>
  );
}
