import { env } from '@/config/env';
import { createAdminApi } from '@/features/admin/api';
import { createHttp } from '@/lib/http';

export const adminHttp = createHttp(env.apiUrl, 'include');
export const adminApi = createAdminApi(adminHttp);
