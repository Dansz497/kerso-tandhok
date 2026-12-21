'use client';

import { useState, type FormEvent } from 'react';
import { adminApi } from '@/di/admin-services';
import { ApiError, errorMessage } from '@/lib/http';
import { Brand } from '@/ui/brand';
import type { AdminSession } from './types';
import styles from './admin.module.css';

export function AdminLogin({ notice, onLogin }: { notice: string; onLogin: (session: AdminSession) => void }) {
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    const form = new FormData(event.currentTarget);
    setBusy(true);
    setError('');
    try {
      await adminApi.login(String(form.get('email')), String(form.get('password')));
      onLogin(await adminApi.me());
    }
    catch (problem) {
      if (problem instanceof ApiError && problem.status === 401) {
        setError('Sesi admin gagal tersimpan. Izinkan cookie untuk situs ini, lalu masuk lagi.');
      } else if (problem instanceof ApiError && problem.status === 403) {
        setError('Akun ini tidak memiliki akses admin.');
      } else {
        setError(errorMessage(problem, 'Login belum berhasil. Coba lagi.'));
      }
    } finally { setBusy(false); }
  }

  return (
    <main className={styles.login}>
      <form className="panel stack" onSubmit={submit}>
        <Brand />
        <h1>Masuk Admin</h1>
        <label className="field">Email<input name="email" type="email" required autoComplete="username" /></label>
        <label className="field">Kata sandi<input name="password" type="password" required autoComplete="current-password" /></label>
        {(error || notice) && <p role="alert" className="notice" data-tone="error">{error || notice}</p>}
        <button className="btn primary" disabled={busy}>{busy ? 'Memeriksa…' : 'Masuk'}</button>
      </form>
    </main>
  );
}
