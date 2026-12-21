'use client';

import { useState, type FormEvent } from 'react';
import { adminApi } from '@/di/admin-services';
import type { Variant } from '@/features/catalog/types';
import { errorMessage } from '@/lib/http';

export function VariantEditor({ menuId, variant, onSave }: { menuId: number; variant: Variant | null; onSave: () => void }) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');

  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (busy) return;
    const fields = new FormData(e.currentTarget);
    setBusy(true);
    setMessage('');
    try {
      await adminApi.saveVariant(menuId, {
        name: String(fields.get('name')).trim(), group_name: String(fields.get('group')).trim() || null,
        price_delta: Number(fields.get('delta')), is_default: fields.has('default'),
        is_available: fields.has('available'), sort_order: Number(fields.get('sort')),
      }, variant?.id);
      onSave();
    } catch (error) { setMessage(errorMessage(error, 'Varian belum tersimpan.')); }
    finally { setBusy(false); }
  }

  return <form className="stack" onSubmit={submit}>
    <label className="field">Nama varian<input name="name" maxLength={100} required defaultValue={variant?.name} /></label>
    <label className="field">Kelompok varian<input name="group" maxLength={100} defaultValue={variant?.group_name ?? ''} placeholder="Porsi atau suhu" /></label>
    <div className="fieldGrid">
      <label className="field">Selisih harga (Rp)<input name="delta" type="number" required min="-2147483648" max="2147483647" defaultValue={variant?.price_delta ?? 0} /></label>
      <label className="field">Urutan tampil<input name="sort" type="number" min="0" max="2147483647" defaultValue={variant?.sort_order ?? 0} /></label>
    </div>
    <label className="row"><input type="checkbox" name="default" defaultChecked={variant?.is_default} /> Pilihan awal</label>
    <label className="row"><input type="checkbox" name="available" defaultChecked={variant?.is_available ?? true} /> Stok tersedia</label>
    {message && <p className="notice" data-tone="error" role="alert">{message}</p>}
    <button className="btn primary" disabled={busy}>{busy ? 'Menyimpan…' : 'Simpan Varian'}</button>
  </form>;
}
