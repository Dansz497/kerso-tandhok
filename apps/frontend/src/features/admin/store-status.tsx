'use client';

import { useEffect, useState } from 'react';
import { adminApi } from '@/di/admin-services';

export function StoreStatus() {
  const [open, setOpen] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    let active = true;
    adminApi.settings().then(store => { if (active) setOpen(store.is_open); })
      .catch(() => { if (active) setError('Status warung belum bisa dimuat.'); });
    return () => { active = false; };
  }, []);

  async function toggle() {
    if (busy || open === null) return;
    setBusy(true);
    setError('');
    try { setOpen((await adminApi.updateSettings({ is_open: !open })).is_open); }
    catch { setError('Status warung belum berubah.'); }
    finally { setBusy(false); }
  }

  return <div className="stack">
    {open !== null && <button className={`btn ${open ? 'primary' : 'outline'}`} type="button" role="switch" aria-checked={open} aria-label="Warung buka" disabled={busy} onClick={toggle}>Warung {open ? 'Buka' : 'Tutup'}</button>}
    {error && <small role="alert">{error}</small>}
  </div>;
}
