'use client';

import { useEffect, useState } from 'react';
import { catalogApi, ordersApi } from '@/di/services';
import type { CartLine } from '@/features/cart/model';
import { itemInput } from '@/features/cart/model';
import { MenuPicker } from '@/features/catalog/menu-picker';
import type { Menu } from '@/features/catalog/types';
import { VaBankField } from '@/features/payments/va-bank-field';
import { ApiError, errorMessage } from '@/lib/http';
import type { Order, VaBank } from './types';

export function TicketAddon({ order, onUpdate }: { order: Order; onUpdate: (order: Order) => void }) {
  const [menus, setMenus] = useState<Menu[] | null>(null);
  const [menu, setMenu] = useState<Menu | null>(null);
  const [item, setItem] = useState<CartLine | null>(null);
  const [vaBank, setVaBank] = useState<VaBank>('bca');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const paymentMethod = order.payment.method;

  useEffect(() => {
    let active = true;
    catalogApi.menus()
      .then(result => { if (active) setMenus(result.filter(menu => menu.is_available && (!menu.variants.length || menu.variants.some(v => v.is_available)))); })
      .catch(() => { if (active) setError('Menu belum bisa dimuat. Tutup panel dan coba lagi.'); });
    return () => { active = false; };
  }, []);

  async function confirm() {
    if (!item || busy || !order.actions.can_add_items_same_ticket) return;
    setBusy(true);
    setError('');
    try {
      onUpdate(await ordersApi.addItems(order.public_token, {
        payment_method: paymentMethod,
        items: [itemInput(item)],
        ...(paymentMethod === 'va' ? { va_bank: vaBank } : {}),
      }));
    }
    catch (problem) {
      setError(problem instanceof ApiError && problem.fields.payment_method
        ? 'Pakai metode bayar yang sama atau buat pesanan baru.' : errorMessage(problem, 'Tagihan tambahan belum bisa dibuat.'));
      setBusy(false);
    }
  }

  return <div className="stack">
    {error && <p className="notice" data-tone="error" role="alert">{error}</p>}
    {item ? <>
      <p>{item.quantity} × {item.name}{item.variant ? ` · ${item.variant}` : ''}</p>
      <p className="notice">Item masuk ke pesanan setelah pembayaran terkonfirmasi.</p>
      {paymentMethod === 'va' && <VaBankField value={vaBank} onChange={setVaBank} disabled={busy} />}
      <button type="button" className="btn primary" onClick={confirm} disabled={busy || !order.actions.can_add_items_same_ticket}>{busy ? 'Membuat Tagihan…' : 'Buat Tagihan Tambahan'}</button>
    </> : menu ? <MenuPicker menu={menu} onAdd={setItem} /> : <>
      {menus?.map(option => <button key={option.id} type="button" className="btn outline" onClick={() => setMenu(option)}>{option.name}</button>)}
      {!menus && !error && <p role="status">Memuat menu…</p>}
      {menus?.length === 0 && <p>Menu tambahan belum tersedia.</p>}
    </>}
  </div>;
}
