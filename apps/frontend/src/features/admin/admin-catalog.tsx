'use client';

import { useEffect, useState, type FormEvent } from 'react';
import { adminApi } from '@/di/admin-services';
import type { Menu, Variant } from '@/features/catalog/types';
import { money } from '@/lib/format';
import { errorMessage } from '@/lib/http';
import { Dialog } from '@/ui/dialog';
import { MenuEditor } from './menu-editor';
import { VariantEditor } from './variant-editor';
import styles from './admin.module.css';

type Editor = { kind: 'menu'; id: number | null } | { kind: 'variant'; menuId: number; variant: Variant | null };

export function AdminCatalog() {
  const [menus, setMenus] = useState<Menu[] | null>(null);
  const [error, setError] = useState('');
  const [editing, setEditing] = useState<Editor | null>(null);
  const [busy, setBusy] = useState(false);
  const [revision, refresh] = useState(0);

  useEffect(() => {
    let active = true;
    adminApi.menus().then(result => {
      if (active) { setMenus(result); setError(''); }
    }).catch(() => { if (active) setError('Katalog admin belum bisa dimuat.'); });
    return () => { active = false; };
  }, [revision]);

  async function apply(action: () => Promise<unknown>) {
    if (busy) return;
    setBusy(true);
    setError('');
    try { await action(); refresh(n => n + 1); }
    catch (problem) { setError(errorMessage(problem, 'Perubahan belum tersimpan.')); }
    finally { setBusy(false); }
  }

  function upload(e: FormEvent<HTMLFormElement>, menuId: number) {
    e.preventDefault();
    const file = new FormData(e.currentTarget).get('image');
    if (!(file instanceof File) || !file.size || file.size > 2 * 1024 * 1024) { setError('Pilih foto berukuran maksimal 2 MB.'); return; }
    void apply(() => adminApi.upload(menuId, file));
  }

  const edited = editing?.kind === 'menu' ? menus?.find(m => m.id === editing.id) ?? null : null;
  const done = () => { setEditing(null); refresh(n => n + 1); };
  return <section className="stack">
    <div className="split"><h2>Menu Warung</h2><button type="button" className="btn primary" onClick={() => setEditing({ kind: 'menu', id: null })}>Tambah Menu</button></div>
    {error && <div className="notice split" data-tone="error" role="alert">{error}<button className="btn outline" onClick={() => refresh(n => n + 1)}>Perbarui</button></div>}
    {!menus && !error && <p role="status">Memuat katalog…</p>}
    {menus?.length === 0 && <p className="notice">Belum ada menu.</p>}
    {menus?.map(menu => <article key={menu.id} className="panel stack">
      <div className="split"><h3>{menu.name}</h3><span className="number">{money(menu.base_price)}</span></div>
      <div className="row">
        <span className="pill" data-tone={menu.is_active && menu.is_available ? undefined : 'warm'}>{!menu.is_active ? 'Nonaktif' : menu.is_available ? 'Tersedia' : 'Habis'}</span>
        <button className="btn outline" onClick={() => setEditing({ kind: 'menu', id: menu.id })}>Edit Menu</button>
        <button className="btn outline" disabled={busy} onClick={() => apply(() => adminApi.saveMenu({ is_available: !menu.is_available }, menu.id))}>{menu.is_available ? 'Tandai Habis' : 'Tandai Tersedia'}</button>
        <button className="btn ghost" disabled={busy} onClick={() => apply(() => adminApi.saveMenu({ is_active: !menu.is_active }, menu.id))}>{menu.is_active ? 'Nonaktifkan' : 'Aktifkan'}</button>
      </div>
      <details className={styles.details}>
        <summary>Varian dan Foto</summary>
        <div className="stack">
          {menu.variants.map(variant => <div className="split" key={variant.id}>
            <span>{variant.name} · <span className="number">{money(variant.effective_price)}</span>{variant.is_available ? '' : ' · Habis'}</span>
            <button className="btn outline" onClick={() => setEditing({ kind: 'variant', menuId: menu.id, variant })}>Edit Varian</button>
          </div>)}
          <div><button className="btn outline" onClick={() => setEditing({ kind: 'variant', menuId: menu.id, variant: null })}>Tambah Varian</button></div>
          <form className="stack" onSubmit={e => upload(e, menu.id)}>
            <label className="field">Foto menu (maks. 2 MB)<input name="image" type="file" accept="image/jpeg,image/png,image/webp" required /></label>
            <div><button className="btn outline" disabled={busy}>Simpan Foto</button></div>
          </form>
        </div>
      </details>
    </article>)}
    {editing?.kind === 'menu' && <Dialog title={edited ? 'Edit Menu' : 'Tambah Menu'} onClose={() => setEditing(null)}><MenuEditor menu={edited} onSave={done} /></Dialog>}
    {editing?.kind === 'variant' && <Dialog title={editing.variant ? 'Edit Varian' : 'Tambah Varian'} onClose={() => setEditing(null)}><VariantEditor menuId={editing.menuId} variant={editing.variant} onSave={done} /></Dialog>}
  </section>;
}
