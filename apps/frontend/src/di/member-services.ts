import { env } from '@/config/env';
import { createMemberApi } from '@/features/promo/api';
import { createHttp } from '@/lib/http';

export const memberApi = createMemberApi(createHttp(env.apiUrl, 'include'));
