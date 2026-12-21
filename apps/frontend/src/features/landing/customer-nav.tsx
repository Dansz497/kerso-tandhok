import Link from 'next/link';
import { routes } from '@/config/routes';
import { Brand } from '@/ui/brand';
import { MobileDock } from './mobile-dock';
import styles from './landing.module.css';

export function CustomerNav() {
  return (
    <>
      <header className={styles.nav}>
        <div className="wrap split">
          <Brand />
          <nav aria-label="Navigasi utama" className={styles.desktopNav}>
            <Link href={routes.menu}>Menu</Link><Link href="/#paket">Paket Hemat</Link>
            <Link href="/#ongkir">Ongkir</Link><Link href="/#cara-pesan">Cara Pesan</Link><Link href="/#bantuan">Lokasi</Link>
          </nav>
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
