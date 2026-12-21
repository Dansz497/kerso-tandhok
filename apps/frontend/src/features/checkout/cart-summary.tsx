'use client';

import { cartTotal, type CartLine } from '@/features/cart/model';
import { writeCart } from '@/features/cart/storage';
import { money } from '@/lib/format';
import styles from './checkout.module.css';

export function CartSummary({ lines, shipping, pending = false }: { lines: CartLine[]; shipping: number | null; pending?: boolean }) {
  const subtotal = cartTotal(lines);

  function changeQuantity(key: string, change: number) {
    writeCart(items => items.map(item => item.key === key
      ? { ...item, quantity: Math.min(99, item.quantity + change) }
      : item).filter(item => item.quantity > 0));
  }

  return (
    <aside className={`panel stack ${styles.summary}`} aria-label="Ringkasan pesanan">
      <h2>Pesanan Kamu</h2>
      <ul className={styles.items}>
        {lines.map(item => <li key={item.key}>
          <div className="split"><strong>{item.name}</strong><span className="number">{money(item.price * item.quantity)}</span></div>
          {item.variant && <small className="muted">{item.variant}</small>}
          {item.notes && <p className="muted">{item.notes}</p>}
          <div className="row">
            <button type="button" className="btn outline" aria-label={`Kurangi ${item.name}`} disabled={pending} onClick={() => changeQuantity(item.key, -1)}>−</button>
            <output className="number" aria-label={`Jumlah ${item.name}`}>{item.quantity}</output>
            <button type="button" className="btn outline" aria-label={`Tambah ${item.name}`} disabled={pending || item.quantity >= 99} onClick={() => changeQuantity(item.key, 1)}>+</button>
          </div>
        </li>)}
      </ul>
      <dl className={styles.totals}>
        <div><dt>Subtotal</dt><dd>{money(subtotal)}</dd></div>
        <div><dt>Ongkir</dt><dd>{shipping === null ? 'Menunggu konfirmasi' : money(shipping)}</dd></div>
        <div><dt>Perkiraan total</dt><dd>{shipping === null ? 'Belum tersedia' : money(subtotal + shipping)}</dd></div>
      </dl>
    </aside>
  );
}
