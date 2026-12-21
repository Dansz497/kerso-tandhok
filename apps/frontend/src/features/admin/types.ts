import type { Category, Variant } from '@/features/catalog/types';
import type { Order, OrderStatus } from '@/features/orders/types';

export interface AdminSession {
  data: { id: number; name: string; email: string; is_admin: true };
  reverb: {
    channel: 'private-admin.orders';
    auth_endpoint: '/broadcasting/auth';
    csrf_token: string;
    key?: string | null;
    host?: string | null;
    port?: number | null;
    scheme?: 'http' | 'https' | null;
  };
}

export interface AdminOrders {
  queue_now: Order[];
  scheduled_pickups: Order[];
  alerts: {
    needs_admin_review: Order[];
    addon_added: Order[];
    out_of_radius: Order[];
    delivery_fee_refund_pending: Order[];
  };
}

export interface AdminSettings {
  store_name: string;
  is_open: boolean;
  store_lat: number | null;
  store_lng: number | null;
  delivery_rate_per_km: number;
  max_delivery_radius_meters: number;
  admin_whatsapp: string | null;
  open_hours_text: string | null;
}

export interface MenuInput {
  name: string;
  category: Category;
  description: string | null;
  base_price: number;
  badge: string | null;
  sort_order: number;
}

export type VariantInput = Pick<Variant, 'name' | 'price_delta' | 'is_default' | 'group_name' | 'sort_order'>;
export type NextStatus = Extract<OrderStatus, 'memasak' | 'proses_pengantaran' | 'selesai' | 'dibatalkan'>;
