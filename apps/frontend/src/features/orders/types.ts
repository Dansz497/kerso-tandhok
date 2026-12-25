import type { PaymentInstruction } from '@/features/payments/types';

export type PaymentMethod = 'qris' | 'ewallet' | 'va' | 'cash_on_pickup';
export type VaBank = 'bca' | 'bni' | 'bri' | 'permata';
export type Fulfillment = 'pickup' | 'delivery';
export type OrderStatus = 'menunggu_pembayaran' | 'pesanan_dibuat' | 'memasak' |
  'proses_pengantaran' | 'selesai' | 'dibatalkan' | 'kedaluwarsa';

export interface ItemInput {
  menu_id: number;
  menu_variant_id: number | null;
  quantity: number;
  notes: string | null;
}

export interface OrderItem extends ItemInput {
  id: number;
  menu_name: string;
  variant_name: string | null;
  unit_price: number;
  line_total: number;
  addon_batch: number;
}

export interface Addon {
  public_token: string;
  status: 'pending_payment' | 'paid' | 'expired' | 'needs_admin_review';
  expires_at: string;
  total_amount: number;
  items: Omit<OrderItem, 'id' | 'addon_batch'>[];
  payment_instruction: PaymentInstruction | null;
}

export interface Order {
  public_token: string;
  formatted_ticket: string | null;
  status: OrderStatus;
  fulfillment_method: Fulfillment;
  queue_kind: 'now' | 'scheduled_pickup';
  scheduled_pickup_at: string | null;
  waiting_count: number | null;
  customer_name: string;
  created_at?: string;
  delivery: {
    address: string | null;
    is_out_of_radius: boolean;
    fee: number;
    fee_refund_pending: boolean;
    pending_switch_expires_at: string | null;
  };
  pricing: { subtotal: number; discount_amount: number; delivery_fee: number; total_amount: number };
  payment: {
    method: PaymentMethod;
    status: 'unpaid' | 'paid' | 'expired' | 'needs_admin_review' | 'cash_on_pickup' | 'refunded';
    expires_at: string | null;
    instruction: PaymentInstruction | null;
  };
  actions: {
    can_cancel: boolean;
    can_add_items_same_ticket: boolean;
    can_switch_fulfillment_method: boolean;
    is_in_kitchen_queue: boolean;
    requires_admin_whatsapp_for_radius: boolean;
  };
  items: OrderItem[];
  pending_addon: Addon | null;
  addons: Addon[];
}

export interface Coordinates { lat: number; lng: number }

export interface DeliveryQuote {
  distance_meters: number;
  max_radius_meters: number;
  is_out_of_radius: boolean;
  delivery_fee: number | null;
  requires_admin_whatsapp: boolean;
}

export type FulfillmentInput =
  | { fulfillment_method: 'pickup'; scheduled_pickup_at: string | null }
  | { fulfillment_method: 'delivery'; delivery_address: string; delivery_lat: number; delivery_lng: number };

export interface AddItemsInput {
  payment_method: PaymentMethod;
  va_bank?: VaBank;
  items: ItemInput[];
}

export type OrderInput = FulfillmentInput & AddItemsInput & {
  customer_name: string;
  customer_whatsapp: string;
};
