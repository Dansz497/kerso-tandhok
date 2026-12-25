import type { Http } from '@/lib/http';
import type { AddItemsInput, Coordinates, DeliveryQuote, FulfillmentInput, Order, OrderInput } from './types';

export function createOrdersApi(http: Http) {
  const ticketPath = (token: string) => `/api/orders/${encodeURIComponent(token)}`;
  return {
    quote: async (body: Coordinates) => (await http<{ data: DeliveryQuote }>('/api/delivery-quotes', { method: 'POST', body })).data,
    create: async (body: OrderInput) => (await http<{ data: Order }>('/api/orders', { method: 'POST', body, credentials: 'include' })).data,
    get: async (token: string, signal?: AbortSignal) => (await http<{ data: Order }>(ticketPath(token), { signal })).data,
    addItems: async (token: string, body: AddItemsInput) => (await http<{ data: Order }>(
      `${ticketPath(token)}/addons`, { method: 'POST', body, credentials: 'include' },
    )).data,
    cancel: async (token: string) => (await http<{ data: Order }>(
      `${ticketPath(token)}/cancel`, { method: 'POST', credentials: 'include' },
    )).data,
    switch: async (token: string, body: FulfillmentInput) => (await http<{ data: Order }>(
      `${ticketPath(token)}/fulfillment-switches`, { method: 'POST', body, credentials: 'include' },
    )).data,
  };
}
