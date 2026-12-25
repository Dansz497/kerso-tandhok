'use client';

import Image from 'next/image';
import { useEffect, useState } from 'react';

export function QrisCode({ imageUrl, payload, description }: {
  imageUrl: string | null;
  payload: string | null;
  description?: string | null;
}) {
  const [imageFailed, setImageFailed] = useState(false);
  const [generated, setGenerated] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const image = imageFailed ? null : imageUrl;

  useEffect(() => {
    if (image || !payload || payload.length > 2048) return;
    let active = true;
    import('qrcode').then(qr => qr.toDataURL(payload, { width: 256, margin: 4, errorCorrectionLevel: 'M' })).then(code => {
      if (active) setGenerated(code);
    }).catch(() => { if (active) setFailed(true); });
    return () => { active = false; };
  }, [image, payload]);

  const source = image ?? generated;
  if (!source) return <p>{failed || !payload || payload.length > 2048 ? 'QRIS belum bisa ditampilkan.' : 'Menyiapkan kode QRIS…'}</p>;
  return (
    <figure className="m-0 grid place-items-center gap-2">
      <Image className="h-auto" alt="Kode QRIS untuk tagihan ini" src={source} width={256} height={256} unoptimized onError={() => {
        if (image) setImageFailed(true);
        else { setGenerated(null); setFailed(true); }
      }} />
      <figcaption className="muted text-center">{description || 'Pindai kode dengan aplikasi pembayaran Anda.'}</figcaption>
    </figure>
  );
}
