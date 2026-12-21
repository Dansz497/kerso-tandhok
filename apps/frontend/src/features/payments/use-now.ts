'use client';

import { useSyncExternalStore } from 'react';

function subscribe(listener: () => void) {
  const timer = setInterval(listener, 1000);
  return () => clearInterval(timer);
}

export const useNow = () => useSyncExternalStore(subscribe, () => Math.floor(Date.now() / 1000), () => 0);
