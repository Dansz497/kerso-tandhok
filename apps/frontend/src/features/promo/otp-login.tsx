'use client';

import { MessageCircle } from 'lucide-react';
import { useState, type FormEvent } from 'react';
import { memberApi } from '@/di/member-services';
import { ApiError, errorMessage } from '@/lib/http';
import type { Member, OtpChallenge } from './api';

export function OtpLogin({ onLogin }: { onLogin: (member: Member) => void }) {
  const [challenge, setChallenge] = useState<OtpChallenge | null>(null);
  const [whatsapp, setWhatsapp] = useState('');
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  const [challengeVersion, setChallengeVersion] = useState(0);

  async function send(number: string) {
    if (busy) return;
    setBusy(true);
    setMessage('');
    try {
      setChallenge(await memberApi.sendOtp(number));
      setChallengeVersion(version => version + 1);
    } catch (error) { setMessage(errorMessage(error, 'Kode masuk belum bisa dikirim. Coba lagi.')); }
    finally { setBusy(false); }
  }

  async function verify(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!challenge || busy) return;
    const code = String(new FormData(event.currentTarget).get('code') ?? '').trim();
    setBusy(true);
    setMessage('');
    try {
      await memberApi.verifyOtp(challenge.whatsapp, code);
      onLogin(await memberApi.me());
    } catch (error) {
      if (error instanceof ApiError && error.status === 401) {
        setChallenge(null);
        setMessage('Sesi member gagal tersimpan. Izinkan cookie untuk situs ini, lalu minta kode baru.');
      } else {
        setMessage(errorMessage(error, 'Kode belum bisa diverifikasi. Coba lagi.'));
      }
    }
    finally { setBusy(false); }
  }

  return <div className="stack">
    {challenge ? (
      <form key={challengeVersion} className="stack" onSubmit={verify}>
        <p>{challenge.delivery_channel === 'log'
          ? 'Mode lokal: kode masuk tersedia di log backend.'
          : 'Periksa pesan WhatsApp untuk kode masuk.'} Kode berlaku selama {Math.ceil(challenge.expires_in_seconds / 60)} menit.</p>
        <label className="field">Kode 6 Digit<input name="code" required inputMode="numeric" autoComplete="one-time-code" pattern="[0-9]{6}" maxLength={6} /></label>
        <button className="btn primary" disabled={busy}>{busy ? 'Memeriksa Kode…' : 'Verifikasi Kode'}</button>
        <div className="row">
          <button className="btn outline" type="button" disabled={busy} onClick={() => send(challenge.whatsapp)}>Kirim Ulang Kode</button>
          <button className="btn ghost" type="button" disabled={busy} onClick={() => { setChallenge(null); setMessage(''); }}>Ganti Nomor</button>
        </div>
      </form>
    ) : (
      <form className="stack" onSubmit={event => { event.preventDefault(); void send(whatsapp.trim()); }}>
        <label className="field">Nomor WhatsApp<input type="tel" required autoComplete="tel" maxLength={32} value={whatsapp} onChange={event => setWhatsapp(event.target.value)} /></label>
        <button className="btn primary" disabled={busy || !whatsapp.trim()}><MessageCircle size={18} aria-hidden />{busy ? 'Meminta Kode…' : 'Minta Kode WhatsApp'}</button>
      </form>
    )}
    {message && <p className="notice" data-tone="error" role="alert">{message}</p>}
  </div>;
}
