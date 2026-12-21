'use client';

import { useSyncExternalStore } from 'react';
import { maxCartLines, validLine, type CartLine } from './model';

const key = 'kerso-cart-v1';
const empty: CartLine[] = [];
let snapshot = empty;
let lastValue: string | null | undefined;
const listeners = new Set<() => void>();

function getCart() {
  try {
    const value = localStorage.getItem(key);
    if (value === lastValue) return snapshot;
    lastValue = value;
    const saved: unknown = value ? JSON.parse(value) : [];
    snapshot = Array.isArray(saved) ? saved.filter(validLine).slice(0, maxCartLines) : empty;
  } catch {
    // An unavailable storage area still allows a cart in this tab.
  }
  return snapshot;
}

function subscribe(listener: () => void) {
  const onStorage = (event: StorageEvent) => { if (event.key === key || event.key === null) listener(); };
  listeners.add(listener);
  window.addEventListener('storage', onStorage);
  return () => { listeners.delete(listener); window.removeEventListener('storage', onStorage); };
}

export function writeCart(update: (current: CartLine[]) => CartLine[]) {
  snapshot = update(getCart());
  try {
    localStorage.setItem(key, JSON.stringify(snapshot));
    lastValue = localStorage.getItem(key);
  } catch {
    // Keep the in-memory snapshot when persistent storage cannot be written.
  }
  for (const listener of listeners) listener();
}

export function useCart() {
  return useSyncExternalStore(subscribe, getCart, () => empty);
}
