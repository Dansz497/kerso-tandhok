'use client';

import { useState, useSyncExternalStore, type FormEvent } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { routes } from '@/config/routes';
import { lastTicket, ticketToken } from './ticket-storage';

function subscribe(listener: () => void) {
  window.addEventListener('storage', listener);
  return () => window.removeEventListener('storage', listener);
}

export function TicketLookup() {
  const router = useRouter();
  const previous = useSyncExternalStore(subscribe, lastTicket, () => null);
  const [invalid, setInvalid] = useState(false);

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const token = ticketToken(String(new FormData(event.currentTarget).get('ticket') ?? ''));
    if (!token) { setInvalid(true); return; }
    router.push(routes.ticket(token));
  }

  return (
    <div className="stack panel">
      {previous && <Link className="btn primary" href={routes.ticket(previous)}>Buka Pesanan Terakhir</Link>}
      <form className="stack" onSubmit={submit}>
        <label className="field">Tautan tiket<input name="ticket" required autoComplete="off" placeholder="Tempel tautan pesanan" aria-invalid={invalid} onChange={() => setInvalid(false)} /></label>
        {invalid && <p className="notice" data-tone="error" role="alert">Tautan tiket tidak valid.</p>}
        <button className="btn outline">Cek Pesanan</button>
      </form>
      <Link className="btn ghost" href={routes.promotion}>Riwayat Pesanan Member</Link>
    </div>
  );
}
