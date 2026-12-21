import type { Http } from '@/lib/http';
import type { Menu, Store } from './types';

export function createCatalogApi(http: Http) {
  return {
    store: async () => (await http<{ data: Store }>('/api/store')).data,
    menus: async () => (await http<{ data: Menu[] }>('/api/menus')).data,
  };
}
