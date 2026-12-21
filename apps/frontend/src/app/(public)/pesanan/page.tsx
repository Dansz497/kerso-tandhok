import { TicketLookup } from '@/features/orders/ticket-lookup';

export const metadata = { title: 'Cek Pesanan' };

export default function OrdersPage() {
  return <main id="utama" className="content stack"><h1>Cek Pesanan</h1><TicketLookup /></main>;
}
