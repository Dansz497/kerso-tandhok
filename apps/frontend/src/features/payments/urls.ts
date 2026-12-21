const snapHosts = new Set(['app.midtrans.com', 'app.sandbox.midtrans.com']);
const qrisHosts = new Set(['api.midtrans.com', 'api.sandbox.midtrans.com']);

function parseUrl(value: string | null | undefined, base?: string) {
  if (!value) return null;
  try {
    const url = new URL(value, base);
    return url.username || url.password ? null : url;
  } catch { return null; }
}

export function snapCheckoutUrl(value: string | null | undefined) {
  const url = parseUrl(value);
  if (!url || url.protocol !== 'https:' || url.port || !snapHosts.has(url.hostname)) return null;
  return url.href;
}

export function qrisImageUrl(value: string | null | undefined, apiUrl: string) {
  const url = parseUrl(value, apiUrl);
  if (!url) return null;
  const remote = url.protocol === 'https:' && !url.port && qrisHosts.has(url.hostname);
  const local = (url.protocol === 'https:' || url.protocol === 'http:') && url.origin === parseUrl(apiUrl)?.origin;
  return remote || local ? url.href : null;
}
