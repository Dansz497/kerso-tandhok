import Link from 'next/link';
import { routes } from '@/config/routes';
import { catalogApi } from '@/di/services';
import { Checkout } from '@/features/checkout/checkout';

export const metadata = { title: 'Keranjang & Checkout' };
export const dynamic = 'force-dynamic';

export default async function CheckoutPage() {
  const store = await catalogApi.store().catch(() => null);
  return (
    <main id="utama" className="content stack">
      <div><Link href={routes.menu} className="btn ghost">← Kembali ke Menu</Link></div>
      <h1>Keranjang &amp; Metode</h1>
      <Checkout store={store} />
    </main>
  );
}
