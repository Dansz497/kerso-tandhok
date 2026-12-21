'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import { adminApi } from '@/di/admin-services';
import { ApiError } from '@/lib/http';
import { connectOrders } from './reverb';
import type { AdminOrders, AdminSession } from './types';

export function useAdminOrders(auth: AdminSession['reverb'], onUnauthorized: () => void) {
  const [orders, setOrders] = useState<AdminOrders | null>(null);
  const [online, setOnline] = useState(false);
  const [error, setError] = useState('');
  const request = useRef<AbortController | null>(null);
  const unauthorized = useRef(onUnauthorized);
  useEffect(() => { unauthorized.current = onUnauthorized; }, [onUnauthorized]);

  const refresh = useCallback(async () => {
    request.current?.abort();
    const controller = new AbortController();
    request.current = controller;
    try {
      const data = await adminApi.orders(controller.signal);
      if (!controller.signal.aborted) { setOrders(data); setError(''); }
    } catch (problem) {
      if (controller.signal.aborted) return;
      if (problem instanceof ApiError && [401, 403].includes(problem.status)) unauthorized.current();
      else setError('Pesanan belum bisa dimuat. Coba perbarui.');
    }
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    const initial = setTimeout(() => void refresh(), 0);
    void connectOrders(auth, () => { if (!controller.signal.aborted) void refresh(); },
      connected => { if (!controller.signal.aborted) setOnline(connected); }, controller.signal).catch(() => {
      if (!controller.signal.aborted) setOnline(false);
    });
    return () => { clearTimeout(initial); controller.abort(); request.current?.abort(); };
  }, [auth, refresh]);

  useEffect(() => {
    if (online) return;
    const timer = setInterval(() => { if (!document.hidden) void refresh(); }, 15000);
    return () => clearInterval(timer);
  }, [online, refresh]);

  return { orders, online, error, refresh };
}
