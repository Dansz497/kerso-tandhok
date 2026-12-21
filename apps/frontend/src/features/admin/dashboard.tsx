'use client';

import { Boxes, ClipboardList, Settings, Wifi, WifiOff } from 'lucide-react';
import { useState } from 'react';
import { adminApi } from '@/di/admin-services';
import { AdminCatalog } from './admin-catalog';
import { AdminOrdersView } from './admin-orders';
import { StoreSettings } from './store-settings';
import { StoreStatus } from './store-status';
import type { AdminSession } from './types';
import { useAdminOrders } from './use-admin-orders';
import styles from './admin.module.css';

const tabs = [
  { key: 'orders', name: 'Pesanan', Icon: ClipboardList },
  { key: 'menu', name: 'Katalog Menu', Icon: Boxes },
  { key: 'store', name: 'Pengaturan Warung', Icon: Settings },
] as const;

export function AdminDashboard({ session, onLogout }: { session: AdminSession; onLogout: (notice?: string) => void }) {
  const [tab, setTab] = useState<(typeof tabs)[number]['key']>('orders');
  const [message, setMessage] = useState('');
  const [leaving, setLeaving] = useState(false);
  const { orders, refresh, online, error } = useAdminOrders(session.reverb, () => {
    onLogout('Sesi admin berakhir. Masuk lagi untuk melanjutkan.');
  });

  async function logout() {
    setLeaving(true);
    setMessage('');
    try { await adminApi.logout(); onLogout(); }
    catch { setMessage('Belum berhasil keluar. Coba lagi.'); setLeaving(false); }
  }

  return (
    <main className={styles.dashboard}>
      <aside className={styles.sidebar}>
        <strong>Kerso Tandhok</strong>
        <nav aria-label="Halaman admin">
          {tabs.map(({ key, name, Icon }) => <button key={key} className="btn ghost" type="button" aria-current={tab === key ? 'page' : undefined} onClick={() => setTab(key)}>
            <Icon size={19} aria-hidden />{name}
          </button>)}
        </nav>
      </aside>
      <div className={styles.workspace}>
        <header className={styles.workspaceHeader}>
          <div>
            <p className="muted">{session.data.name}</p>
            <div className={styles.titleRow}>
              <h1>{tabs.find(item => item.key === tab)?.name}</h1>
              <span className="pill" data-tone={online ? undefined : 'warm'}>
                {online ? <Wifi size={14} aria-hidden /> : <WifiOff size={14} aria-hidden />}
                {online ? 'Terhubung' : 'Pembaruan berkala'}
              </span>
            </div>
          </div>
          <div className={`row ${styles.headerActions}`}>
            {tab === 'orders' && <StoreStatus />}
            <button className="btn outline" onClick={logout} disabled={leaving}>Keluar</button>
          </div>
        </header>
        {message && <p className="notice" data-tone="error" role="alert">{message}</p>}
        {tab === 'orders' && <AdminOrdersView orders={orders} error={error} refresh={refresh} />}
        {tab !== 'store' && <AdminCatalog />}
        {tab === 'store' && <StoreSettings />}
      </div>
    </main>
  );
}
