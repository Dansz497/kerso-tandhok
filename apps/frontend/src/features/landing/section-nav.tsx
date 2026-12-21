'use client';

import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { useLayoutEffect, useRef, useState, useSyncExternalStore } from 'react';
import { routes } from '@/config/routes';
import styles from './section-nav.module.css';

const sections = [
  [routes.menu, 'Menu'], ['/#paket', 'Paket Hemat'], ['/#ongkir', 'Ongkir'],
  ['/#cara-pesan', 'Cara Pesan'], ['/#bantuan', 'Lokasi'],
] as const;

function subscribeToHash(listener: () => void) {
  const navigation = (window as Window & { navigation?: EventTarget }).navigation;
  let subscribed = true;
  const onEntryChange = () => {
    // Next.js writes history during a React insertion effect.
    queueMicrotask(() => { if (subscribed) listener(); });
  };

  window.addEventListener('hashchange', listener);
  navigation?.addEventListener('currententrychange', onEntryChange);
  return () => {
    subscribed = false;
    window.removeEventListener('hashchange', listener);
    navigation?.removeEventListener('currententrychange', onEntryChange);
  };
}

export function SectionNav() {
  const onHome = usePathname() === routes.home;
  const hash = useSyncExternalStore(subscribeToHash, () => window.location.hash, () => '');
  const current = onHome ? `/${hash || routes.menu.slice(1)}` : null;
  const [hovered, setHovered] = useState<string | null>(null);
  const highlighted = hovered ?? current;
  const nav = useRef<HTMLElement>(null);
  const SectionLink = onHome ? 'a' : Link;

  useLayoutEffect(() => {
    const track = nav.current;
    const selected = track?.querySelector<HTMLAnchorElement>('[data-highlighted]');
    if (!track || !selected) return;

    const placeIndicator = () => {
      track.style.setProperty('--indicator-left', `${selected.offsetLeft}px`);
      track.style.setProperty('--indicator-width', `${selected.offsetWidth}px`);
    };

    placeIndicator();
    const observer = new ResizeObserver(placeIndicator);
    observer.observe(track);
    observer.observe(selected);
    return () => observer.disconnect();
  }, [highlighted]);

  return (
    <nav ref={nav} aria-label="Navigasi utama" className={styles.track} onPointerLeave={() => setHovered(null)}>
      <span className={styles.overlay} aria-hidden="true"><span className={styles.indicator} /></span>
      {sections.map(([href, label]) => (
        <SectionLink key={href} href={onHome ? href.slice(1) : href}
          onPointerEnter={event => { if (event.pointerType === 'mouse') setHovered(href); }}
          aria-current={href === current ? 'location' : undefined} data-highlighted={href === highlighted || undefined}>
          {label}
        </SectionLink>
      ))}
    </nav>
  );
}
