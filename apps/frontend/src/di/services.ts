import { env } from '@/config/env';
import { createCatalogApi } from '@/features/catalog/api';
import { createOrdersApi } from '@/features/orders/api';
import { createHttp } from '@/lib/http';

const http = createHttp(env.apiUrl, 'omit');
export const catalogApi = createCatalogApi(http);
export const ordersApi = createOrdersApi(http);
