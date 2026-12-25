'use client';

import { useCallback, useEffect, useState } from 'react';
import { memberApi } from '@/di/member-services';
import { ApiError } from '@/lib/http';
import type { Member } from './api';
import { MemberHistory } from './member-history';
import { OtpLogin } from './otp-login';

export function MemberPanel({ otpAvailable, googleUrl, oauthMessage }: {
  otpAvailable: boolean;
  googleUrl: string | null;
  oauthMessage: string | null;
}) {
  const [member, setMember] = useState<Member | null | undefined>(undefined);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const clearMember = useCallback(() => setMember(null), []);

  useEffect(() => {
    const controller = new AbortController();
    memberApi.me(controller.signal).then(profile => {
      if (!controller.signal.aborted) setMember(profile);
    }).catch(problem => {
      if (controller.signal.aborted) return;
      setMember(null);
      if (!(problem instanceof ApiError) || problem.status !== 401) setError('Sesi member belum bisa diperiksa.');
    });
    return () => controller.abort();
  }, []);

  async function logout() {
    if (busy) return;
    setBusy(true);
    setError('');
    try { await memberApi.logout(); clearMember(); }
    catch (problem) {
      if (problem instanceof ApiError && problem.status === 401) clearMember();
      else setError('Belum berhasil keluar. Coba lagi.');
    } finally { setBusy(false); }
  }

  if (member === undefined) return <p className="panel" role="status">Memeriksa sesi member…</p>;
  if (member) return <>
    <section className="panel stack">
      <div className="split"><h2>Halo, {member.name}</h2><button className="btn outline" type="button" onClick={logout} disabled={busy}>Keluar</button></div>
      {member.has_promo_access && <p className="muted">Akun member aktif untuk promo yang tersedia.</p>}
      {error && <p role="alert" className="notice" data-tone="error">{error}</p>}
    </section>
    <MemberHistory key={member.id} onSessionExpired={clearMember} />
  </>;

  return <section className="panel stack" aria-labelledby="member-login-heading">
    <h2 id="member-login-heading">{otpAvailable ? 'Pilih Cara Masuk' : 'Masuk Akun Member'}</h2>
    {(error || oauthMessage) && <p role="alert" className="notice" data-tone="error">{error || oauthMessage}</p>}
    {otpAvailable && <OtpLogin onLogin={profile => { setError(''); setMember(profile); }} />}
    {googleUrl
      ? <a className={`btn ${otpAvailable ? 'outline' : 'primary'}`} href={googleUrl}>Masuk dengan Google</a>
      : <button className="btn outline" disabled>Masuk dengan Google belum tersedia</button>}
  </section>;
}
