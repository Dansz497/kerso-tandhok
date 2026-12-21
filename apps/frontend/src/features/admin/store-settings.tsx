'use client';

import { useEffect, useState, type FormEvent } from 'react';
import { adminApi } from '@/di/admin-services';
import { errorMessage } from '@/lib/http';
import type { AdminSettings } from './types';

function coordinate(form: FormData, field: string) {
  const value = String(form.get(field) ?? '').trim();
  return value === '' ? null : Number(value);
}

export function StoreSettings() {
  const [store, setStore] = useState<AdminSettings | null>(null);
  const [error, setError] = useState('');
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let active = true;
    adminApi.settings().then(result => { if (active) setStore(result); }).catch(() => { if (active) setError('Pengaturan belum bisa dimuat.'); });
    return () => { active = false; };
  }, []);

  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (busy) return;
    const fields = new FormData(e.currentTarget);
    const latitude = coordinate(fields, 'lat');
    const longitude = coordinate(fields, 'lng');
    setSaved(false);
    setError('');
    if ((latitude === null) !== (longitude === null)) { setError('Isi kedua koordinat warung atau kosongkan keduanya.'); return; }
    setBusy(true);
    try {
      setStore(await adminApi.updateSettings({
        is_open: fields.has('is_open'), open_hours_text: String(fields.get('hours')).trim() || null,
        admin_whatsapp: String(fields.get('phone')).trim() || null, store_lat: latitude, store_lng: longitude,
        delivery_rate_per_km: Number(fields.get('rate')), max_delivery_radius_meters: Number(fields.get('radius')),
      }));
      setSaved(true);
    } catch (problem) { setError(errorMessage(problem, 'Pengaturan belum tersimpan.')); }
    finally { setBusy(false); }
  }

  if (!store) return <p role="status">{error || 'Memuat pengaturan…'}</p>;
  return <form className="panel stack" onSubmit={submit}>
    <h2>{store.store_name}</h2>
    <label className="row"><input name="is_open" type="checkbox" defaultChecked={store.is_open} /> Warung buka</label>
    <div className="fieldGrid">
      <label className="field">Jam buka<input name="hours" maxLength={255} defaultValue={store.open_hours_text ?? ''} /></label>
      <label className="field">Nomor WhatsApp warung<input name="phone" type="tel" maxLength={32} defaultValue={store.admin_whatsapp ?? ''} /></label>
    </div>
    <div className="fieldGrid">
      <label className="field">Latitude<input name="lat" type="number" step="any" min="-90" max="90" defaultValue={store.store_lat ?? ''} /></label>
      <label className="field">Longitude<input name="lng" type="number" step="any" min="-180" max="180" defaultValue={store.store_lng ?? ''} /></label>
    </div>
    <div className="fieldGrid">
      <label className="field">Ongkir per km (Rp)<input name="rate" type="number" min="0" max="2147483647" required defaultValue={store.delivery_rate_per_km} /></label>
      <label className="field">Jangkauan antar (m)<input name="radius" type="number" min="1" max="2147483647" required defaultValue={store.max_delivery_radius_meters} /></label>
    </div>
    {error && <p className="notice" data-tone="error" role="alert">{error}</p>}
    {saved && <p className="notice" data-tone="success" role="status">Pengaturan tersimpan.</p>}
    <div><button className="btn primary" disabled={busy}>{busy ? 'Menyimpan…' : 'Simpan Pengaturan'}</button></div>
  </form>;
}
