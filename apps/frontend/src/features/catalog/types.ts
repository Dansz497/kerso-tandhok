export type Category = 'makanan' | 'minuman';

export interface Store {
  store_name: string;
  is_open: boolean;
  open_hours_text: string | null;
  admin_whatsapp: string | null;
  currency: 'IDR';
  delivery: { rate_per_km: number; max_radius_meters: number; has_store_coordinates: boolean };
  payment: { countdown_seconds: number; grace_seconds: number; gateway_configured: boolean };
  ordering: { max_add_on_count: number | null; daily_ticket_reset: boolean };
  auth: { whatsapp_otp: boolean; google_configured: boolean; google_redirect_path: string };
}

export interface Variant {
  id: number;
  menu_id: number;
  name: string;
  group_name: string | null;
  price_delta: number;
  effective_price: number;
  is_default: boolean;
  is_available: boolean;
  sort_order: number;
}

export interface Menu {
  id: number;
  name: string;
  slug: string;
  category: Category;
  description: string | null;
  base_price: number;
  badge: string | null;
  image_url: string | null;
  is_available: boolean;
  is_active: boolean;
  sort_order: number;
  variants: Variant[];
}
