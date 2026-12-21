import type { Menu } from '@/features/catalog/types';
import type { Order } from '@/features/orders/types';
import type { Http } from '@/lib/http';
import type { AdminOrders, AdminSession, AdminSettings, MenuInput, NextStatus, VariantInput } from './types';

export function createAdminApi(http: Http) {
  const settings = '/api/admin/settings';
  const menus = '/api/admin/menus';
  const orders = '/api/admin/orders';
  return {
    me: (signal?: AbortSignal) => http<AdminSession>('/api/admin/me', { signal }),
    login: (email: string, password: string) => http<AdminSession>('/api/admin/login', { method: 'POST', body: { email, password } }),
    logout: () => http<void>('/api/admin/logout', { method: 'POST' }),
    orders: async (signal?: AbortSignal) => (await http<{ data: AdminOrders }>(orders, { signal })).data,
    settings: async () => (await http<{ data: AdminSettings }>(settings)).data,
    updateSettings: async (body: Partial<AdminSettings>) => (await http<{ data: AdminSettings }>(settings, { method: 'PATCH', body })).data,
    menus: async () => (await http<{ data: Menu[] }>(menus)).data,
    saveMenu: async (body: Partial<MenuInput & { is_active: boolean; is_available: boolean }>, id?: number) => (
      await http<{ data: Menu }>(id === undefined ? menus : `${menus}/${id}`, { method: id === undefined ? 'POST' : 'PATCH', body })
    ).data,
    saveVariant: (menuId: number, body: Partial<VariantInput & { is_available: boolean }>, variantId?: number) => http<unknown>(
      variantId === undefined ? `${menus}/${menuId}/variants` : `${menus}/${menuId}/variants/${variantId}`,
      { method: variantId === undefined ? 'POST' : 'PATCH', body },
    ),
    upload: (menuId: number, file: File) => {
      const body = new FormData();
      body.set('image', file);
      return http<unknown>(`${menus}/${menuId}/image`, { method: 'POST', body });
    },
    setStatus: (token: string, status?: NextStatus, clear_alerts = false) => http<{ data: Order }>(
      `${orders}/${encodeURIComponent(token)}/status`, { method: 'PATCH', body: { status, clear_alerts } },
    ),
    outOfRadius: (token: string, delivery_fee: number) => http<{ data: Order }>(
      `${orders}/${encodeURIComponent(token)}/out-of-radius`, { method: 'PATCH', body: { delivery_fee } },
    ),
  };
}
