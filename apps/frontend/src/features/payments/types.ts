export interface PaymentInstruction {
  status: 'ready' | 'gateway_unavailable';
  provider: string | null;
  payment_reference: string | null;
  checkout_url: string | null;
  qris_payload: string | null;
  qris_image_url: string | null;
  va_bank: string | null;
  va_number: string | null;
  message: string | null;
}
