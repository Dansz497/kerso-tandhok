'use client';

import { useState } from 'react';

export function VirtualAccount({ bank, number }: { bank: string | null; number: string }) {
  const [message, setMessage] = useState('');

  async function copyNumber() {
    try {
      await navigator.clipboard.writeText(number);
      setMessage('Nomor VA tersalin.');
    } catch {
      setMessage('Salin nomor VA secara manual.');
    }
  }

  return (
    <div className="notice stack">
      <div className="split">
        <div className="min-w-0">
          <p className="muted">Virtual Account{bank ? ` ${bank}` : ''}</p>
          <strong className="number wrap-anywhere text-lg">{number}</strong>
        </div>
        <button type="button" className="btn outline" onClick={copyNumber}>Salin Nomor VA</button>
      </div>
      <p className={message ? undefined : 'sr-only'} role="status">{message}</p>
    </div>
  );
}
