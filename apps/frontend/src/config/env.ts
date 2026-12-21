export const env = {
  apiUrl: process.env.NEXT_PUBLIC_API_URL || 'http://127.0.0.1:8000',
  reverb: {
    host: process.env.NEXT_PUBLIC_REVERB_HOST || '127.0.0.1',
    port: Number(process.env.NEXT_PUBLIC_REVERB_PORT || '8080'),
    secure: process.env.NEXT_PUBLIC_REVERB_SCHEME === 'https',
    key: process.env.NEXT_PUBLIC_REVERB_APP_KEY || '',
  },
};

const localHosts = ['localhost', '127.0.0.1'];

export function resolveApiUrl(apiUrl: string, browserHostname?: string) {
  if (!browserHostname || !localHosts.includes(browserHostname)) return apiUrl;
  const url = new URL(apiUrl);
  if (!localHosts.includes(url.hostname) || url.hostname === browserHostname) return apiUrl;

  url.hostname = browserHostname;
  return url.href;
}
