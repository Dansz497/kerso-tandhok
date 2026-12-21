'use client';

import { useEffect, useState } from 'react';
import { adminApi } from '@/di/admin-services';
import { ApiError } from '@/lib/http';
import { AdminLogin } from './admin-login';
import { AdminDashboard } from './dashboard';
import type { AdminSession } from './types';

export function AdminShell() {
  const [session, setSession] = useState<AdminSession | null | undefined>();
  const [notice, setNotice] = useState('');
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    const controller = new AbortController();
    adminApi.me(controller.signal).then(result => {
      if (!controller.signal.aborted) setSession(result);
    }).catch(error => {
      if (controller.signal.aborted) return;
      if (error instanceof ApiError && [401, 403].includes(error.status)) setSession(null);
      else setFailed(true);
    });
    return () => controller.abort();
  }, [attempt]);

  if (failed) return <main className="content stack"><h1>Admin Warung</h1><p>Sesi admin belum bisa diperiksa.</p><div><button className="btn outline" onClick={() => { setFailed(false); setAttempt(a => a + 1); }}>Coba Lagi</button></div></main>;
  if (session === undefined) return <main className="content" role="status">Memeriksa sesi admin…</main>;
  if (!session) return <AdminLogin notice={notice} onLogin={setSession} />;
  return <AdminDashboard session={session} onLogout={(message = '') => { setNotice(message); setSession(null); }} />;
}
