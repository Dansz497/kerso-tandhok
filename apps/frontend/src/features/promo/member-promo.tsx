import Link from 'next/link';
import { routes } from '@/config/routes';
import { MemberPanel } from './member-panel';
import styles from './member-promo.module.css';

export function MemberPromo({ otpAvailable, googleUrl, oauthMessage }: {
  otpAvailable: boolean;
  googleUrl: string | null;
  oauthMessage: string | null;
}) {
  return (
    <main id="utama" className="content">
      <div className={`stack mx-auto ${styles.page}`}>
        <section className={`stack text-cream ${styles.hero}`} aria-labelledby="promo-heading">
          <h1 id="promo-heading">Masuk untuk Klaim Promo</h1>
          <p className="text-soft">Anda tetap bisa langsung pesan tanpa akun.</p>
        </section>
        <MemberPanel otpAvailable={otpAvailable} googleUrl={googleUrl} oauthMessage={oauthMessage} />
        <Link href={routes.menu} className="btn primary">Kembali ke Menu</Link>
      </div>
    </main>
  );
}
