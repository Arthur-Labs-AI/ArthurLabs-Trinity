'use client';
import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import { defaultDownloadPlatform, type DownloadPlatform, type DownloadProductId } from '@/lib/download-links';

type Selection = Record<DownloadProductId, DownloadPlatform>;
const initial: Selection = { studio: 'windows', nexus: 'windows', sentry: 'windows', suite: 'windows' };
const DownloadContext = createContext<{
  selection: Selection;
  select: (product: DownloadProductId, platform: DownloadPlatform) => void;
}>({ selection: initial, select: () => {} });

export function DownloadPreferences({ children }: { children: ReactNode }) {
  const [selection, setSelection] = useState(initial);
  const manuallySelected = useRef(new Set<DownloadProductId>());
  useEffect(() => {
    const device = `${navigator.platform} ${navigator.userAgent}`;
    const preferred: DownloadPlatform = /Android/i.test(device) ? 'android' : /Mac/i.test(device) ? 'macos' : 'windows';
    setSelection(previous => Object.fromEntries(Object.keys(previous).map(key => {
      const product = key as DownloadProductId;
      return [product, manuallySelected.current.has(product) ? previous[product] : defaultDownloadPlatform(product, preferred)];
    })) as Selection);
  }, []);
  function select(product: DownloadProductId, platform: DownloadPlatform) {
    manuallySelected.current.add(product);
    setSelection(previous => ({ ...previous, [product]: defaultDownloadPlatform(product, platform) }));
  }
  return <DownloadContext.Provider value={{ selection, select }}>{children}</DownloadContext.Provider>;
}

export function useDownloadPlatform(product: DownloadProductId) {
  const { selection, select } = useContext(DownloadContext);
  return { platform: selection[product], select: (platform: DownloadPlatform) => select(product, platform) };
}
