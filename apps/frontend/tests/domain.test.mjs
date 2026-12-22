import assert from 'node:assert/strict';
import test from 'node:test';
import { resolveApiUrl } from '../src/config/env.ts';
import { addLine, cartLine, cartTotal, itemInput, maxCartLines, validLine } from '../src/features/cart/model.ts';
import { createOrdersApi } from '../src/features/orders/api.ts';
import { ticketToken } from '../src/features/orders/ticket-storage.ts';
import { qrisImageUrl, snapCheckoutUrl } from '../src/features/payments/urls.ts';

test('Browser API requests match the local frontend hostname without changing remote or server URLs', () => {
  const api = 'http://127.0.0.1:8000';
  const localhost = 'http://localhost:8000';
  assert.equal(new URL('/api/admin/me', resolveApiUrl(api, 'localhost')).href, `${localhost}/api/admin/me`);
  assert.equal(new URL('/broadcasting/auth', resolveApiUrl(localhost, '127.0.0.1')).href, `${api}/broadcasting/auth`);
  assert.equal(resolveApiUrl(api, '127.0.0.1'), api);
  assert.equal(resolveApiUrl(api), api);
  assert.equal(resolveApiUrl('https://api.example.test', 'localhost'), 'https://api.example.test');
  assert.equal(resolveApiUrl(api, 'app.example.test'), api);
});

test('Cart uses the server variant price and keeps different notes separate', () => {
  const menu = { id: 1, name: 'Soto', base_price: 10_000 };
  const hot = { id: 2, name: 'Besar', effective_price: 13_000 };
  const first = cartLine(menu, hot, 2, '  Sambal pisah ');
  const second = cartLine(menu, hot, 1, 'Tanpa sambal');
  const lines = addLine(addLine(addLine([], first), first), second);

  assert.equal(lines.length, 2);
  assert.equal(lines[0].quantity, 4);
  assert.equal(cartTotal(lines), 65_000);
  assert.deepEqual(itemInput(first), { menu_id: 1, menu_variant_id: 2, quantity: 2, notes: 'Sambal pisah' });
  assert.equal(validLine({ ...first, quantity: 1.5 }), false);
  const full = Array.from({ length: maxCartLines }, (_, i) => ({ ...first, key: String(i) }));
  assert.equal(addLine(full, first), full);
});

test('Ticket lookup only passes a UUID to the local ticket route', () => {
  const token = '01900000-0000-7000-8000-000000000000';
  assert.equal(ticketToken(`http://127.0.0.1:3000/pesanan/${token}?share=true`), token);
  assert.equal(ticketToken('https://example.org/bukan-tiket'), null);
  assert.equal(ticketToken('javascript:alert(1)'), null);
});

test('Order cancellation and VA add-ons use the encoded ticket path and include credentials', async () => {
  const requests = [];
  const cancelled = { status: 'dibatalkan', actions: { can_cancel: false } };
  const api = createOrdersApi(async (path, options) => {
    requests.push({ path, options });
    return { data: path.endsWith('/cancel') ? cancelled : {} };
  });
  const addon = { payment_method: 'va', va_bank: 'bri', items: [] };

  await api.addItems('ticket/id', addon);
  assert.equal(await api.cancel('ticket/id'), cancelled);
  assert.deepEqual(requests, [
    { path: '/api/orders/ticket%2Fid/addons', options: { method: 'POST', body: addon, credentials: 'include' } },
    { path: '/api/orders/ticket%2Fid/cancel', options: { method: 'POST', credentials: 'include' } },
  ]);
});

test('Midtrans instructions accept hosted checkout and QR images from the expected origins', () => {
  const api = 'http://127.0.0.1:8000';
  const snap = 'https://app.sandbox.midtrans.com/snap/v2/vtweb/sandbox-test';
  const qris = 'https://api.midtrans.com/v2/qris/test/qr-code';
  assert.equal(snapCheckoutUrl(snap), snap);
  assert.equal(snapCheckoutUrl('https://app.midtrans.com.example.test/pay'), null);
  assert.equal(snapCheckoutUrl('http://app.midtrans.com/pay'), null);
  assert.equal(snapCheckoutUrl('javascript:alert(1)'), null);
  assert.equal(qrisImageUrl(qris, api), qris);
  const gopay = 'https://api.sandbox.midtrans.com/v2/gopay/test/qr-code';
  assert.equal(qrisImageUrl(gopay, api), gopay);
  assert.equal(qrisImageUrl('/storage/test-qr.png', api), `${api}/storage/test-qr.png`);
  assert.equal(qrisImageUrl('//example.test/test-qr.png', api), null);
});
