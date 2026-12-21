'use client';

import { ShoppingBag } from 'lucide-react';
import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { routes } from '@/config/routes';
import { useCart } from '@/features/cart/storage';
import styles from './landing.module.css';

export function MobileDock() {
  const count = useCart().reduce((sum, item) => sum + item.quantity, 0);
  const path = usePathname();
  if (path !== routes.home) return null;
  return (
    <nav className={styles.dock} data-has-items={count > 0} aria-label="Menu dan keranjang">
      <Link href={routes.menu} className="btn outline">Menu</Link>
      <Link href={routes.checkout} className="btn primary">
        <ShoppingBag size={17} aria-hidden /> Keranjang{count ? ` (${count})` : ''}
      </Link>
    </nav>
  );
}
