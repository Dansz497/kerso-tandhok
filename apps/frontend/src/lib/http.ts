import { resolveApiUrl } from '@/config/env';

export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
    readonly fields: Record<string, string[]> = {},
  ) {
    super(message);
    this.name = 'ApiError';
  }
}

type Options = Omit<RequestInit, 'body'> & { body?: object };
export type Http = <T>(path: string, options?: Options) => Promise<T>;

export function createHttp(origin: string, credentials: RequestCredentials, send?: typeof fetch): Http {
  return async <T>(path: string, options: Options = {}) => {
    const { body, ...init } = options;
    const headers = new Headers(init.headers);
    headers.set('Accept', 'application/json');
    if (body && !(body instanceof FormData)) headers.set('Content-Type', 'application/json');
    const timeout = AbortSignal.timeout(10000);
    const apiUrl = resolveApiUrl(origin, typeof window === 'undefined' ? undefined : window.location.hostname);
    const response = await (send ?? fetch)(new URL(path, apiUrl), {
      cache: 'no-store',
      credentials,
      ...init,
      headers,
      body: body instanceof FormData ? body : body ? JSON.stringify(body) : undefined,
      signal: init.signal ? AbortSignal.any([init.signal, timeout]) : timeout,
    });

    if (response.status === 204) return undefined as T;
    if (!response.ok) {
      const error = await response.json().catch(() => null);
      throw new ApiError(response.status, error?.message ?? 'Permintaan gagal.', error?.errors);
    }
    return response.json() as Promise<T>;
  };
}

export function errorMessage(error: unknown, fallback = 'Koneksi bermasalah. Coba lagi.') {
  if (!(error instanceof ApiError)) return fallback;
  if (error.status === 429) return 'Terlalu banyak percobaan. Tunggu sebentar lalu coba lagi.';
  return error.status === 422 ? Object.values(error.fields).flat()[0] ?? error.message : fallback;
}
