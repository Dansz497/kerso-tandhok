'use client';

import { useRef, useState, type FormEvent } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { routes } from '@/config/routes';
import { ordersApi } from '@/di/services';
import { itemInput } from '@/features/cart/model';
import { useCart, writeCart } from '@/features/cart/storage';
import type { Store } from '@/features/catalog/types';
import { DeliveryFields, fulfillmentInput, type LocationQuote } from '@/features/orders/delivery-fields';
import { payments } from '@/features/orders/labels';
import { saveTicket } from '@/features/orders/ticket-storage';
import type { Fulfillment, PaymentMethod, VaBank } from '@/features/orders/types';
import { VaBankField } from '@/features/payments/va-bank-field';
import { errorMessage } from '@/lib/http';
import { CartSummary } from './cart-summary';
import styles from './checkout.module.css';

export function Checkout({ store }: { store: Store | null }) {
  const cart = useCart();
  const router = useRouter();
  const [method, setMethod] = useState<Fulfillment>('pickup');
  const [payment, setPayment] = useState<PaymentMethod>('cash_on_pickup');
  const [vaBank, setVaBank] = useState<VaBank>('bca');
  const [location, setLocation] = useState<LocationQuote | null>(null);
  const [message, setMessage] = useState('');
  const [busy, setBusy] = useState(false);
  const locked = useRef(false);
  const quoteNeedsAdmin = method === 'delivery' && location?.quote.is_out_of_radius;
  const gatewayReady = store?.payment.gateway_configured === true;
  const canPayOnline = quoteNeedsAdmin ? Boolean(store?.admin_whatsapp) : gatewayReady;
  const canSubmit = payment === 'cash_on_pickup' ? method === 'pickup' : canPayOnline && (method === 'pickup' || location !== null);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (locked.current || !store?.is_open || !cart.length || !canSubmit) return;
    const form = new FormData(event.currentTarget);
    const receiving = fulfillmentInput(form, location);
    if (!receiving) { setMessage('Isi alamat dan gunakan lokasi untuk melanjutkan.'); return; }
    setMessage('');
    locked.current = true;
    setBusy(true);
    try {
      const order = await ordersApi.create({
        ...receiving, payment_method: payment, items: cart.map(itemInput),
        ...(payment === 'va' ? { va_bank: vaBank } : {}),
        customer_name: String(form.get('name')).trim(), customer_whatsapp: String(form.get('whatsapp')).trim(),
      });
      saveTicket(order.public_token);
      writeCart(() => []);
      router.push(routes.ticket(order.public_token));
    } catch (error) {
      setMessage(errorMessage(error, 'Status pengiriman pesanan belum diketahui. Periksa koneksi sebelum mencoba lagi.'));
      locked.current = false;
      setBusy(false);
    }
  }

  if (!cart.length && !busy) return <div className="panel stack"><p>Keranjang masih kosong.</p><div><Link href={routes.menu} className="btn primary">Lihat Menu</Link></div></div>;
  return (
    <form className={styles.layout} onSubmit={submit}>
      <div className={`stack ${styles.fields}`}>
        <fieldset className="panel stack" disabled={busy} aria-labelledby="receiving-heading">
          <h2 id="receiving-heading">Cara Terima Pesanan</h2>
          <div className="fieldGrid">
            {(['pickup', 'delivery'] as const).map(value => (
              <label className={`row ${styles.option}`} key={value}>
                <input name="fulfillment" type="radio" value={value} checked={method === value} onChange={() => {
                  setMethod(value);
                  setLocation(null);
                  if (value === 'delivery' && payment === 'cash_on_pickup') setPayment('qris');
                  if (value === 'pickup') setPayment('cash_on_pickup');
                }} />{value === 'pickup' ? 'Ambil Sendiri' : 'Antar ke Alamat'}
              </label>
            ))}
          </div>
          {method === 'pickup' ? <label className="field">Jadwal ambil (opsional, WIB)<input name="scheduled" type="datetime-local" /></label>
            : <DeliveryFields location={location} onLocation={setLocation} hasCoordinates={store?.delivery.has_store_coordinates} phone={store?.admin_whatsapp} />}
        </fieldset>
      </div>
      <CartSummary lines={cart} shipping={method === 'pickup' ? 0 : location?.quote.delivery_fee ?? null} pending={busy} />
      <div className={`stack ${styles.submit}`}>
        <fieldset className="panel stack" disabled={busy} aria-labelledby="customer-heading">
          <h2 id="customer-heading">Info Pemesan</h2>
          <label className="field">Nama<input name="name" required maxLength={100} autoComplete="name" /></label>
          <label className="field">Nomor WhatsApp<input name="whatsapp" required maxLength={32} type="tel" autoComplete="tel" /></label>
          <label className="field">Cara Bayar
            <select value={payment} onChange={e => setPayment(e.target.value as PaymentMethod)}
              aria-describedby={store && !canPayOnline ? 'online-payment-status' : undefined}>
              {(Object.entries(payments) as [PaymentMethod, string][]).filter(([value]) => method === 'pickup' || value !== 'cash_on_pickup').map(([value, label]) => (
                <option key={value} value={value} disabled={value !== 'cash_on_pickup' && !canPayOnline}>{label}</option>
              ))}
            </select>
          </label>
          {payment === 'va' && <VaBankField value={vaBank} onChange={setVaBank} disabled={!canPayOnline} />}
          {store && !canPayOnline && <p id="online-payment-status" className="notice" role="status">
            {quoteNeedsAdmin ? 'Nomor WhatsApp warung belum tersedia untuk konfirmasi ongkir.' : 'Pembayaran online belum tersedia. Untuk memesan sekarang, pilih Ambil Sendiri dan Bayar di Tempat.'}
          </p>}
        </fieldset>
        {message && <p className="notice" data-tone="error" role="alert">{message}</p>}
        {store?.is_open !== true && <p className="notice">{store ? 'Warung sedang tutup.' : 'Status warung belum bisa diperiksa.'}</p>}
        <button type="submit" className="btn primary" disabled={busy || store?.is_open !== true || !canSubmit}>
          {busy ? 'Mengirim Pesanan…' : 'Buat Pesanan'}
        </button>
      </div>
    </form>
  );
}
