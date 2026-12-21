'use client';

import { useState, type FormEvent } from 'react';
import { adminApi } from '@/di/admin-services';
import type { Category, Menu } from '@/features/catalog/types';
import { errorMessage } from '@/lib/http';

export function MenuEditor({ menu, onSave }: { menu: Menu | null; onSave: (menu: Menu) => void }) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');

  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (busy) return;
    const fields = new FormData(e.currentTarget);
    setBusy(true);
    setMessage('');
    try {
      const saved = await adminApi.saveMenu({
        name: String(fields.get('name')).trim(), category: fields.get('category') as Category,
        base_price: Number(fields.get('price')), description: String(fields.get('description')).trim() || null,
        badge: String(fields.get('badge')).trim() || null, sort_order: Number(fields.get('sort')),
      }, menu?.id);
      onSave(saved);
    } catch (error) { setMessage(errorMessage(error, 'Menu belum tersimpan.')); }
    finally { setBusy(false); }
  }

  return <form className="stack" onSubmit={submit}>
    <label className="field">Nama menu<input name="name" required maxLength={120} defaultValue={menu?.name} /></label>
    <div className="fieldGrid">
      <label className="field">Kategori<select name="category" defaultValue={menu?.category ?? 'makanan'}><option value="makanan">Makanan</option><option value="minuman">Minuman</option></select></label>
      <label className="field">Harga dasar (Rp)<input name="price" required type="number" min="0" max="2147483647" defaultValue={menu?.base_price} /></label>
    </div>
    <label className="field">Deskripsi<textarea name="description" maxLength={2000} defaultValue={menu?.description ?? ''} /></label>
    <div className="fieldGrid">
      <label className="field">Label menu<input name="badge" maxLength={64} defaultValue={menu?.badge ?? ''} /></label>
      <label className="field">Urutan tampil<input name="sort" type="number" min="0" max="2147483647" defaultValue={menu?.sort_order ?? 0} /></label>
    </div>
    {message && <p className="notice" data-tone="error" role="alert">{message}</p>}
    <button className="btn primary" disabled={busy}>{busy ? 'Menyimpan…' : 'Simpan Menu'}</button>
  </form>;
}
