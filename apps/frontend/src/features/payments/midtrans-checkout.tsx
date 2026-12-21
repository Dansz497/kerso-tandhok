'use client';

import { useEffect, useRef, useState, type MouseEvent } from 'react';

const messages = {
  ready: '',
  opening: 'Membuka Midtrans di tab baru…',
  waiting: 'Lanjutkan pembayaran di tab Midtrans. Tiket ini memeriksa status secara otomatis.',
  unconfirmed: 'Pembayaran belum terkonfirmasi. Jika sudah bayar, simpan tautan tiket untuk cek lagi. Buka ulang hanya jika tab Midtrans belum terbuka.',
};

export function MidtransCheckout({ url, expires, helpUrl }: { url: string; expires: number; helpUrl: string | null }) {
  const [phase, setPhase] = useState<keyof typeof messages>('ready');
  const launchLocked = useRef(false);
  const opening = phase === 'opening' || phase === 'waiting';

  useEffect(() => {
    if (!opening) return;
    const progress = setTimeout(() => setPhase('waiting'), 1000);
    const recovery = setTimeout(() => {
      launchLocked.current = false;
      setPhase('unconfirmed');
    }, 10000);
    return () => {
      clearTimeout(progress);
      clearTimeout(recovery);
    };
  }, [opening]);

  function open(event: MouseEvent<HTMLAnchorElement>) {
    if (launchLocked.current || Date.now() >= expires) {
      event.preventDefault();
      return;
    }
    launchLocked.current = true;
    setPhase('opening');
  }

  return <div className="stack">
    <div>
      <a className={phase === 'unconfirmed' ? 'btn outline' : 'btn primary'} href={url} target="_blank" rel="noopener noreferrer"
        aria-disabled={opening || undefined} onClick={open}
        onAuxClick={event => { if (event.button === 1) open(event); }}>
        {phase === 'unconfirmed' ? 'Buka Ulang Midtrans' : 'Bayar lewat Midtrans'}
      </a>
    </div>
    <p role="status" className={phase === 'ready' ? 'sr-only' : 'notice'}>{messages[phase]}</p>
    {phase === 'unconfirmed' && helpUrl && <div><a className="btn outline" href={helpUrl}>Hubungi Warung</a></div>}
  </div>;
}
