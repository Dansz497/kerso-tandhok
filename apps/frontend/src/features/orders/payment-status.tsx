import { PaymentInstructions } from '@/features/payments/payment-instructions';
import { money } from '@/lib/format';
import { Countdown } from './countdown';
import type { Order } from './types';
import styles from './ticket.module.css';

export function PaymentStatus({ order, helpUrl }: { order: Order; helpUrl: string | null }) {
  const pending = order.status === 'menunggu_pembayaran';
  const switchExpiry = order.delivery.pending_switch_expires_at;
  const expiresAt = switchExpiry ?? (pending ? order.payment.expires_at : null);
  const waitForFee = order.actions.requires_admin_whatsapp_for_radius && !expiresAt;
  const addon = order.pending_addon;
  const paid = order.payment.status === 'paid' && !switchExpiry && !waitForFee;
  const needsReview = order.payment.status === 'needs_admin_review';
  const refund = order.delivery.fee_refund_pending;
  if (!pending && !expiresAt && !addon && !paid && !needsReview && !refund && !waitForFee) return null;

  return (
    <section className={`panel stack ${styles.payment}`} aria-labelledby="payment-status">
      <h2 id="payment-status">Status Pembayaran</h2>
      {paid && <p className="notice" data-tone="success" role="status">Pembayaran pesanan terkonfirmasi.</p>}
      {waitForFee && <p className="notice">Menunggu konfirmasi ongkir dari warung.</p>}
      {expiresAt && (
        <div className="stack">
          <div className="split">
            <strong>{switchExpiry ? 'Pembayaran ganti ke Antar' : money(order.pricing.total_amount)}</strong>
            <Countdown expiresAt={expiresAt} />
          </div>
          {switchExpiry && <p>Pesanan tetap Ambil Sendiri sampai pembayaran terkonfirmasi.</p>}
          <PaymentInstructions instruction={order.payment.instruction} expiresAt={expiresAt} helpUrl={helpUrl} />
        </div>
      )}
      {addon && <div className="stack">
        <div className="split"><strong>Tagihan tambahan</strong><strong className="number">{money(addon.total_amount)}</strong></div>
        <p><Countdown expiresAt={addon.expires_at} /></p>
        <p>Item tambahan masuk setelah pembayaran terkonfirmasi.</p>
        <PaymentInstructions instruction={addon.payment_instruction} expiresAt={addon.expires_at} helpUrl={helpUrl} />
      </div>}
      {needsReview && <p className="notice">Pembayaran perlu dicek admin.</p>}
      {refund && <p className="notice">Ongkir dikembalikan tunai saat pengambilan. Hubungi warung jika perlu bantuan.</p>}
    </section>
  );
}
