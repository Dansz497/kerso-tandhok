'use client';

import { useState, type FormEvent } from 'react';
import { adminApi } from '@/di/admin-services';
import { fulfillmentLabel, statusLabel } from '@/features/orders/labels';
import type { Order, OrderStatus } from '@/features/orders/types';
import { dateTime, money } from '@/lib/format';
import { errorMessage } from '@/lib/http';
import type { AdminOrders, NextStatus } from './types';
import styles from './admin.module.css';

const labels = {
  needs_admin_review: 'Perlu Cek Admin', addon_added: 'Tambahan Item',
  out_of_radius: 'Di Luar Jangkauan Antar', delivery_fee_refund_pending: 'Kembalikan Ongkir',
};
const nextStatus: Partial<Record<OrderStatus, NextStatus>> = {
  pesanan_dibuat: 'memasak', memasak: 'proses_pengantaran', proses_pengantaran: 'selesai',
};
const columns = [
  { status: 'pesanan_dibuat', label: 'Pesanan Dibuat' },
  { status: 'memasak', label: 'Memasak' },
  { status: 'proses_pengantaran', label: 'Diantar / Siap Diambil' },
] as const;

function OrderCard({ order, refresh, alert }: { order: Order; refresh: () => void; alert?: keyof typeof labels }) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  const next = nextStatus[order.status];
  async function mutate(action: () => Promise<unknown>) {
    if (busy) return;
    setBusy(true);
    setMessage('');
    try { await action(); refresh(); }
    catch (error) { setMessage(errorMessage(error, 'Perubahan belum tersimpan.')); }
    finally { setBusy(false); }
  }
  function setFee(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const value = Number(new FormData(event.currentTarget).get('fee'));
    void mutate(() => adminApi.outOfRadius(order.public_token, value));
  }
  return <article className={`${styles.orderCard} stack`} data-alert={alert}>
    <div className="split"><h3 className="number">{order.formatted_ticket ?? 'Belum Bertiket'}</h3><span className="pill" data-tone={alert ? 'warm' : undefined}>{statusLabel(order.status, order.fulfillment_method)}</span></div>
    <strong>{order.customer_name} <span className="text-soft">· {fulfillmentLabel[order.fulfillment_method]}</span></strong>
    {order.scheduled_pickup_at && <p className="text-soft">{dateTime(order.scheduled_pickup_at)}</p>}
    <p className="text-soft">{order.items.map(item => `${item.quantity}× ${item.menu_name}${item.variant_name ? ` (${item.variant_name})` : ''}`).join(', ')}</p>
    {order.items.some(item => item.notes) && <p className="text-soft">{order.items.filter(item => item.notes).map(item => `${item.menu_name}: ${item.notes}`).join(' · ')}</p>}
    <strong className="number">{money(order.pricing.total_amount)}</strong>
    {message && <p className="notice" data-tone="error" role="alert">{message}</p>}
    {alert === 'out_of_radius' ? <form className="stack" onSubmit={setFee}>
      <label className="field">Ongkir kurir (Rp)<input name="fee" type="number" min="0" max="2147483647" required /></label>
      <button className="btn primary" disabled={busy}>Tetapkan Ongkir</button>
    </form> : alert ? <button type="button" className="btn dark" disabled={busy} onClick={() => mutate(() => adminApi.setStatus(order.public_token, undefined, true))}>Tandai Ditangani</button> : next && <div className="row">
      <button type="button" className="btn primary" disabled={busy} onClick={() => mutate(() => adminApi.setStatus(order.public_token, next))}>{statusLabel(next, order.fulfillment_method)}</button>
      {next !== 'selesai' && <button type="button" className="btn dark" disabled={busy} onClick={() => {
        if (window.confirm('Batalkan pesanan ini?')) void mutate(() => adminApi.setStatus(order.public_token, 'dibatalkan'));
      }}>Batalkan</button>}
    </div>}
  </article>;
}

export function AdminOrdersView({ orders, error, refresh }: { orders: AdminOrders | null; error: string; refresh: () => void }) {
  const [tab, setTab] = useState<'queue_now' | 'scheduled_pickups'>('queue_now');
  const queue = orders?.[tab] ?? [];
  const alerts = orders ? Object.entries(orders.alerts).filter(([, entries]) => entries.length > 0) : [];
  return (
    <section className="stack">
      {alerts.length > 0 && <section className={`${styles.alerts} stack`} aria-labelledby="admin-alerts-title">
        <h2 id="admin-alerts-title">Perlu Tindakan</h2>
        <div className={`${styles.ordersGrid} items-start`}>
          {alerts.map(([key, entries]) => {
            const alert = key as keyof typeof labels;
            return <div className="stack" key={key}>
              <h3 className="text-base">{labels[alert]}</h3>
              <div className={styles.ordersGrid}>{entries.map(order => <OrderCard key={order.public_token} order={order} alert={alert} refresh={refresh} />)}</div>
            </div>;
          })}
        </div>
      </section>}
      <div className="split">
        <div className="row" role="group" aria-label="Jenis antrean">
          <button className={`btn ${tab === 'queue_now' ? 'primary' : 'outline'}`} aria-pressed={tab === 'queue_now'} onClick={() => setTab('queue_now')}>Antrean Sekarang ({orders?.queue_now.length ?? '–'})</button>
          <button className={`btn ${tab === 'scheduled_pickups' ? 'primary' : 'outline'}`} aria-pressed={tab === 'scheduled_pickups'} onClick={() => setTab('scheduled_pickups')}>Pickup Terjadwal ({orders?.scheduled_pickups.length ?? '–'})</button>
        </div>
        <button className="btn outline" onClick={refresh}>Perbarui</button>
      </div>
      {error && <p role="alert" className="notice" data-tone="error">{error}</p>}
      {tab === 'queue_now' && queue.length > 0 ? (
        <>
          <div className={styles.board}>
            {columns.map(({ status, label }) => {
              const group = queue.filter(order => order.status === status);
              return <div key={status} className={styles.column}>
                <h3>{label} <span className="number">({group.length})</span></h3>
                {group.map(order => <OrderCard key={order.public_token} order={order} refresh={refresh} />)}
              </div>;
            })}
          </div>
          {queue.some(order => !columns.some(column => column.status === order.status)) && <div className={styles.ordersGrid}>
            {queue.filter(order => !columns.some(column => column.status === order.status)).map(order => <OrderCard key={order.public_token} order={order} refresh={refresh} />)}
          </div>}
        </>
      ) : <div className={styles.ordersGrid}>{queue.map(order => <OrderCard key={order.public_token} order={order} refresh={refresh} />)}</div>}
      {orders && !queue.length && <p className="notice">Belum ada pesanan dalam antrean ini.</p>}
      {!orders && !error && <p role="status">Memuat pesanan…</p>}
    </section>
  );
}
