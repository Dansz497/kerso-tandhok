import Link from 'next/link';
import { routes } from '@/config/routes';
import { Brand } from '@/ui/brand';
import { MobileDock } from './mobile-dock';
import { SectionNav } from './section-nav';
import styles from './landing.module.css';

export function CustomerNav() {
  return (
    <>
      <header className={styles.nav}>
        <div className="wrap split">
          <Brand />
          <SectionNav />
          <div className="row">
            <Link className="btn outline" href={routes.tickets}>Cek Pesanan</Link>
            <Link className={`btn primary ${styles.desktopOrder}`} href={routes.menu}>Pesan Sekarang</Link>
          </div>
        </div>
      </header>
      <MobileDock />
    </>
  );
}
