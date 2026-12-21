import { Soup } from 'lucide-react';
import Image from 'next/image';
import { env } from '@/config/env';
import type { Menu } from './types';
import styles from './menu.module.css';

const references: Record<string, string> = {
  soto: '/menu/soto.jpg', kopi: '/menu/kopi.jpg', teh: '/menu/teh.jpg', 'es-jeruk': '/menu/es-jeruk.jpg',
};

function remotePhoto(value: string | null) {
  if (!value) return null;
  try {
    const url = new URL(value, env.apiUrl);
    return ['https:', 'http:'].includes(url.protocol) ? url.href : null;
  } catch { return null; }
}

export function MenuPhoto({ menu }: { menu: Menu }) {
  const remote = remotePhoto(menu.image_url);
  const source = remote ?? references[menu.slug];
  return (
    <div className={styles.photo}>
      {source ? <Image src={source} alt={menu.name} fill sizes="(max-width: 960px) 46vw, 300px" unoptimized={Boolean(remote)} /> : <Soup size={36} aria-hidden />}
    </div>
  );
}
