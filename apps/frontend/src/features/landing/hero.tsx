import { Gift } from 'lucide-react';
import Image from 'next/image';
import Link from 'next/link';
import { routes } from '@/config/routes';
import type { Store } from '@/features/catalog/types';
import styles from './landing.module.css';

export function Hero({ store }: { store: Store | null }) {
  const status = store ? (store.is_open ? 'Buka sekarang' : 'Warung tutup') : 'Status warung belum tersedia';
  return (
    <>
      <section aria-labelledby="landing-heading" className={styles.hero}>
        <div className={styles.heroPhoto}>
          <Image src="/menu/hero.jpg" alt="Semangkuk soto dengan suwiran ayam, telur, dan jeruk nipis" fill sizes="(max-width: 640px) 68vw, 56vw" preload />
        </div>
        <div className={`wrap ${styles.heroCopy}`}>
          <span className="pill" data-tone={store?.is_open ? undefined : 'warm'}>{status}</span>
          <h1 id="landing-heading"><span className={styles.shortTitle}>Soto hangat<br />dari warung.</span><span className={styles.longTitle}>Soto hangat,<br />langsung dari warung.</span></h1>
          <p>Pesan langsung.<br className={styles.mobileBreak} /> Bisa diantar atau ambil sendiri.</p>
          <Link className="btn primary" href={routes.menu}>Lihat Menu</Link>
        </div>
      </section>
      <aside className={styles.promo} aria-label="Promo member">
        <div className="wrap split">
          <div className="row">
            <Gift size={22} aria-hidden />
            <div><strong>Promo member</strong><small>Kerso Topup segera</small></div>
          </div>
          <Link className="btn dark" href={routes.promotion}>Daftar</Link>
        </div>
      </aside>
    </>
  );
}
