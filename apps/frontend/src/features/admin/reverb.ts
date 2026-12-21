import { env } from '@/config/env';
import { adminHttp } from '@/di/admin-services';
import type { AdminSession } from './types';

const orderEvents = [
  '.order.confirmed', '.order.addon_added', '.order.method_switched', '.order.late_payment_flagged', '.order.status_changed',
];

export async function connectOrders(
  auth: AdminSession['reverb'], refresh: () => void, online: (connected: boolean) => void, signal: AbortSignal,
) {
  const key = auth.key || env.reverb.key;
  if (!key || auth.channel !== 'private-admin.orders' || auth.auth_endpoint !== '/broadcasting/auth') return;
  const host = auth.host || env.reverb.host;
  const port = auth.port ?? env.reverb.port;
  const secure = auth.scheme ? auth.scheme === 'https' : env.reverb.secure;
  const [{ default: Echo }, { default: Pusher }] = await Promise.all([import('laravel-echo'), import('pusher-js')]);
  if (signal.aborted) return;

  const pusher = new Pusher(key, {
    cluster: 'mt1', wsHost: host, wsPort: port, wssPort: port,
    forceTLS: secure, enabledTransports: ['ws', 'wss'], disableStats: true,
    channelAuthorization: {
      transport: 'ajax',
      customHandler: ({ socketId, channelName }, callback) => {
        adminHttp<{ auth: string }>(auth.auth_endpoint, {
          method: 'POST', body: { socket_id: socketId, channel_name: channelName },
          headers: { 'X-CSRF-TOKEN': auth.csrf_token }, signal,
        }).then(value => callback(null, value), error => callback(error, null));
      },
    },
  });
  const echo = new Echo({ broadcaster: 'reverb', client: pusher, namespace: false });
  const name = auth.channel.replace(/^private-/, '');
  const channel = echo.private(name);
  channel.subscribed(() => { online(true); refresh(); }).error(() => online(false));
  for (const event of orderEvents) channel.listen(event, refresh);
  pusher.connection.bind('disconnected', () => online(false));
  pusher.connection.bind('unavailable', () => online(false));
  signal.addEventListener('abort', () => { echo.leave(name); echo.disconnect(); }, { once: true });
}
