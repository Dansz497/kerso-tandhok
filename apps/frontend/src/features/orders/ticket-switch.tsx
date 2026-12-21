'use client';

import { useState, type FormEvent } from 'react';
import { ordersApi } from '@/di/services';
import { errorMessage } from '@/lib/http';
import { DeliveryFields, fulfillmentInput, type LocationQuote } from './delivery-fields';
import type { Order } from './types';

export function TicketSwitch({ order, phone, onUpdate }: { order: Order; phone: string | null; onUpdate: (order: Order) => void }) {
  const toDelivery = order.fulfillment_method === 'pickup';
  const [location, setLocation] = useState<LocationQuote | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy || !order.actions.can_switch_fulfillment_method) return;
    const input = fulfillmentInput(new FormData(event.currentTarget), location);
    if (!input) { setMessage('Periksa alamat dan lokasi antar.'); return; }
    setBusy(true);
    setMessage('');
    try { onUpdate(await ordersApi.switch(order.public_token, input)); }
    catch (error) { setMessage(errorMessage(error, 'Cara terima belum bisa diubah.')); setBusy(false); }
  }

  return <form onSubmit={submit} className="stack">
    <input type="hidden" name="fulfillment" value={toDelivery ? 'delivery' : 'pickup'} />
    {toDelivery ? <>
      <p>Untuk beralih ke Antar, bayar makanan dan ongkir dalam 10 menit.</p>
      <DeliveryFields location={location} onLocation={setLocation} phone={phone} />
    </> : <>
      {order.payment.status === 'paid' && order.delivery.fee > 0 && <p className="notice">Ongkir yang sudah dibayar dikembalikan tunai saat pengambilan.</p>}
      <label className="field">Jadwal ambil (opsional, WIB)<input name="scheduled" type="datetime-local" /></label>
    </>}
    {message && <p className="notice" data-tone="error" role="alert">{message}</p>}
    <button className="btn primary" disabled={busy || !order.actions.can_switch_fulfillment_method}>{busy ? 'Mengubah…' : toDelivery ? 'Ganti ke Antar' : 'Ganti ke Ambil Sendiri'}</button>
  </form>;
}
