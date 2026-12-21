import Link from 'next/link';
import { routes } from '@/config/routes';
import { catalogApi, ordersApi } from '@/di/services';
import { Ticket } from '@/features/orders/ticket';
import { ticketToken } from '@/features/orders/ticket-storage';
import { ApiError } from '@/lib/http';

export const metadata = { title: 'Tiket Pesanan', robots: { index: false, follow: false }, referrer: 'no-referrer' as const };

export default async function TicketPage({ params }: { params: Promise<{ token: string }> }) {
  const { token } = await params;
  if (!ticketToken(token)) return <TicketError missing />;
  const [order, store] = await Promise.allSettled([ordersApi.get(token), catalogApi.store()]);
  if (order.status === 'rejected') return <TicketError missing={order.reason instanceof ApiError && order.reason.status === 404} />;
  return <main id="utama" className="content"><Ticket initial={order.value} phone={store.status === 'fulfilled' ? store.value.admin_whatsapp : null} /></main>;
}

function TicketError({ missing }: { missing: boolean }) {
  return <main id="utama" className="content stack"><h1>{missing ? 'Tiket Tidak Ditemukan' : 'Tiket Belum Bisa Dimuat'}</h1>
    <p>{missing ? 'Periksa kembali tautan pesanan Anda.' : 'Muat ulang halaman untuk mencoba lagi.'}</p>
    <div><Link className="btn outline" href={routes.tickets}>Cek Pesanan</Link></div>
  </main>;
}
