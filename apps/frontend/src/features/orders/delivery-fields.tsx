'use client';

import { MapPin } from 'lucide-react';
import { useState } from 'react';
import { ordersApi } from '@/di/services';
import { ApiError, errorMessage } from '@/lib/http';
import { money, whatsapp } from '@/lib/format';
import type { Coordinates, DeliveryQuote, FulfillmentInput } from './types';

export type LocationQuote = { coordinates: Coordinates; quote: DeliveryQuote };

export function fulfillmentInput(data: FormData, location?: LocationQuote | null): FulfillmentInput | null {
  if (data.get('fulfillment') === 'delivery') {
    const address = String(data.get('address') ?? '').trim();
    if (!location || !address) return null;
    return { fulfillment_method: 'delivery', delivery_address: address, delivery_lat: location.coordinates.lat, delivery_lng: location.coordinates.lng };
  }
  const scheduled = String(data.get('scheduled') ?? '');
  return { fulfillment_method: 'pickup', scheduled_pickup_at: scheduled ? new Date(`${scheduled}+07:00`).toISOString() : null };
}

function currentCoordinates(): Promise<Coordinates> {
  return new Promise((resolve, reject) => {
    if (!navigator.geolocation) { reject(new Error('Lokasi tidak tersedia.')); return; }
    navigator.geolocation.getCurrentPosition(
      ({ coords }) => resolve({ lat: coords.latitude, lng: coords.longitude }), reject,
      { timeout: 10000, maximumAge: 30000 },
    );
  });
}

export function DeliveryFields({ location, onLocation, hasCoordinates = true, phone }: {
  location: LocationQuote | null;
  onLocation: (location: LocationQuote | null) => void;
  hasCoordinates?: boolean;
  phone?: string | null;
}) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  const quote = location?.quote;
  const chat = whatsapp(phone);

  async function locate() {
    setBusy(true);
    setMessage('');
    onLocation(null);
    try {
      const coordinates = await currentCoordinates().catch(() => null);
      if (!coordinates) { setMessage('Lokasi belum terbaca. Izinkan akses lokasi lalu coba lagi.'); return; }
      onLocation({ coordinates, quote: await ordersApi.quote(coordinates) });
    } catch (error) {
      setMessage(error instanceof ApiError && error.fields.store_coordinates
        ? 'Lokasi warung belum tersedia. Anda bisa pilih Ambil Sendiri.'
        : errorMessage(error, 'Ongkir belum bisa dihitung. Coba lagi.'));
    } finally { setBusy(false); }
  }

  return (
    <div className="stack">
      <label className="field">Alamat antar<textarea name="address" required maxLength={500} autoComplete="street-address" /></label>
      {hasCoordinates ? (
        <button type="button" className="btn outline" onClick={locate} disabled={busy}>
          <MapPin size={18} aria-hidden /> {busy ? 'Membaca lokasi…' : location ? 'Perbarui Lokasi' : 'Gunakan Lokasi Saya'}
        </button>
      ) : <p className="notice">Lokasi warung belum tersedia. Anda bisa pilih Ambil Sendiri.</p>}
      {message && <p className="notice" data-tone="error" role="alert">{message}</p>}
      {quote && (
        <div className="notice" role="status">
          {quote.is_out_of_radius ? <>
            <p>Alamat di luar jangkauan antar. Ongkir menunggu konfirmasi warung.</p>
            {chat && <a href={chat} className="btn ghost">Hubungi Warung</a>}
          </> : <p className="number">{quote.distance_meters} m · Ongkir <strong>{money(quote.delivery_fee ?? 0)}</strong></p>}
        </div>
      )}
    </div>
  );
}
