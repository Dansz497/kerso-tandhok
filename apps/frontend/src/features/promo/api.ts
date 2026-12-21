import type { Order } from '@/features/orders/types';
import type { Http } from '@/lib/http';

export interface Member {
  id: number;
  name: string;
  is_admin: boolean;
  has_promo_access: boolean;
}

export interface OtpChallenge {
  whatsapp: string;
  expires_in_seconds: number;
  delivery_channel: string;
}

export function createMemberApi(http: Http) {
  return {
    me: async (signal?: AbortSignal) => (await http<{ data: Member }>('/api/me', { signal })).data,
    sendOtp: async (whatsapp: string) => (await http<{ data: OtpChallenge }>('/api/auth/whatsapp/otp', {
      method: 'POST', body: { whatsapp },
    })).data,
    verifyOtp: async (whatsapp: string, code: string) => (await http<{ data: Member }>('/api/auth/whatsapp/verify', {
      method: 'POST', body: { whatsapp, code, remember: false },
    })).data,
    history: async (signal?: AbortSignal) => (await http<{ data: Order[] }>('/api/me/orders', { signal })).data,
    logout: () => http<void>('/api/auth/logout', { method: 'POST' }),
  };
}
