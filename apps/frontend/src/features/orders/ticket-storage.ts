const key = 'kerso-last-ticket-v1';
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

export function ticketToken(value: string) {
  const end = value.trim().replace(/\/$/, '').split(/[?#]/)[0].split('/').pop();
  return end && uuid.test(end) ? end : null;
}

export function saveTicket(token: string) {
  if (!uuid.test(token)) return;
  try { localStorage.setItem(key, token); } catch { /* The ticket URL remains usable. */ }
}

export function lastTicket() {
  if (typeof window === 'undefined') return null;
  try { return ticketToken(localStorage.getItem(key) ?? ''); } catch { return null; }
}
