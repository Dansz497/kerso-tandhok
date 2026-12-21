import { MapPin, ShoppingBag } from 'lucide-react';
import Image from 'next/image';
import Link from 'next/link';
import { routes } from '@/config/routes';
import type { Store } from '@/features/catalog/types';
import { money, whatsapp } from '@/lib/format';
import { Brand } from '@/ui/brand';
import styles from './landing.module.css';

export function Offers() {
  return (
    <section className={`${styles.section} ${styles.warm}`} id="paket">
      <div className={`wrap ${styles.offer}`}>
        <h2>Paket Hemat</h2>
        <div className={styles.offerPhotos}>
          <div className={styles.offerPhoto}><Image src="/menu/soto.jpg" alt="Soto" fill sizes="(max-width: 640px) 98px, 300px" /></div>
          <div className={styles.offerPhoto}><Image src="/menu/teh.jpg" alt="Teh" fill sizes="(max-width: 640px) 0px, 220px" /></div>
        </div>
        <p><strong>Soto + minum</strong><br />Lihat pilihan paket saat tersedia di menu.</p>
        <Link className="btn outline" href={routes.menu}>Pilih Paket</Link>
      </div>
    </section>
  );
}

export function FulfillmentInfo({ store }: { store: Store | null }) {
  return (
    <section className={styles.section} id="ongkir">
      <div className="wrap stack">
        <h2>Antar atau Ambil Sendiri</h2>
        <div className={styles.twoColumns}>
          <div className={`panel stack ${styles.delivery}`}>
            <h3 className="row"><MapPin size={19} aria-hidden /> Diantar</h3>
            {store && <strong className="number">{money(store.delivery.rate_per_km)}/km</strong>}
            <p>Izinkan lokasi untuk cek ongkir. Hubungi warung jika alamat di luar jangkauan antar.</p>
          </div>
          <div className={`panel stack ${styles.pickup}`}>
            <h3 className="row"><ShoppingBag size={19} aria-hidden /> Ambil sendiri</h3>
            <strong>Gratis ongkir</strong><p>Atur waktu ambil. Bisa bayar di warung.</p>
          </div>
        </div>
      </div>
    </section>
  );
}

export function OrderingInfo() {
  return (
    <>
      <section className={`${styles.section} ${styles.warm}`} id="cara-pesan">
        <div className={`wrap ${styles.twoColumns}`}>
          <div className="stack">
            <h2>Cara Pesan</h2>
            <ol className={styles.steps}>
              <li>Pilih menu dan catatan.</li><li>Pilih cara terima dan bayar.</li><li>Pantau pesanan dari tautan tiket.</li>
            </ol>
          </div>
          <div className={styles.sampleTicket}>
            <small>Contoh tiket</small><strong className="number">#014</strong>
            <p>3 pesanan di depan Anda</p><small>Dibuat · Memasak · Diantar / Siap diambil · Selesai</small>
          </div>
        </div>
      </section>
      <section className={styles.section}>
        <div className="wrap stack">
          <h2>Perlu ubah pesanan?</h2>
          <p><strong>Tambah menu</strong><br />Gunakan metode bayar online yang sama selama status masih Pesanan Dibuat.</p>
          <p><strong>Ganti cara terima</strong><br />Bisa sebelum pesanan mulai diantar atau siap diambil.</p>
        </div>
      </section>
    </>
  );
}

export function Support({ store }: { store: Store | null }) {
  const chat = whatsapp(store?.admin_whatsapp);
  return (
    <>
      <section className={`${styles.section} ${styles.contact}`} id="bantuan">
        <div className="wrap stack">
          <h2>Lokasi &amp; Bantuan</h2>
          <p>{store?.open_hours_text ?? 'Jam buka belum tersedia.'}</p>
          {chat ? <a className={`btn primary ${styles.fit}`} href={chat}>Bantuan WhatsApp</a> : <p>Nomor WhatsApp warung belum tersedia.</p>}
        </div>
      </section>
      <footer className={styles.footer}>
        <div className="wrap split"><Brand dark /><Link className="btn ghost" href={routes.tickets}>Cek Pesanan</Link></div>
      </footer>
    </>
  );
}
