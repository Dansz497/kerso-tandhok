import type { Fulfillment, OrderStatus, PaymentMethod } from './types';

const statuses: Record<OrderStatus, string> = {
  menunggu_pembayaran: 'Menunggu Pembayaran', pesanan_dibuat: 'Pesanan Dibuat', memasak: 'Memasak',
  proses_pengantaran: 'Proses Pengantaran', selesai: 'Selesai', dibatalkan: 'Dibatalkan', kedaluwarsa: 'Kedaluwarsa',
};

export const payments: Record<PaymentMethod, string> = {
  qris: 'QRIS', ewallet: 'Dompet Digital', va: 'Transfer Bank', cash_on_pickup: 'Bayar di Tempat',
};

export const fulfillmentLabel: Record<Fulfillment, string> = { pickup: 'Ambil Sendiri', delivery: 'Antar' };
export function statusLabel(status: OrderStatus, method: Fulfillment) {
  return status === 'proses_pengantaran' && method === 'pickup' ? 'Siap Diambil' : statuses[status];
}
