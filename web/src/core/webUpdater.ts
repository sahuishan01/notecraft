import { useEffect } from 'react';

const MIN_CHECK_INTERVAL_MS = 30_000;
const PERIODIC_CHECK_MS = 5 * 60_000;

export function extractIndexAssetPath(html: string): string | null {
  const match = /<script[^>]+src=["'](\/assets\/index-[^"']+\.js)["']/i.exec(html);
  return match?.[1] ?? null;
}

export function getLoadedEntryScriptSrc(): string | null {
  if (typeof document === 'undefined' || typeof window === 'undefined') return null;
  const el = document.querySelector('script[src*="/assets/index-"]');
  const src = el?.getAttribute('src');
  if (!src) return null;
  try {
    return new URL(src, window.location.origin).pathname;
  } catch {
    return src;
  }
}

export async function checkForWebUpdate(options?: {
  currentSrc?: string | null;
  fetchFn?: typeof fetch;
}): Promise<boolean> {
  const current = options?.currentSrc ?? getLoadedEntryScriptSrc();
  if (!current) return false;

  const fetchImpl = options?.fetchFn ?? fetch;
  try {
    const res = await fetchImpl('/', {
      cache: 'no-store',
      credentials: 'same-origin',
      headers: { Accept: 'text/html' },
    });
    if (!res.ok) return false;
    const html = await res.text();
    const latest = extractIndexAssetPath(html);
    return Boolean(latest && latest !== current);
  } catch {
    return false;
  }
}

export function useAutoReloadOnWebUpdate(onBeforeReload?: () => void): void {
  useEffect(() => {
    if (typeof document === 'undefined' || typeof window === 'undefined') return;
    const current = getLoadedEntryScriptSrc();
    if (!current) return;

    let lastCheckedAt = Date.now();
    let reloading = false;

    const checkAndReload = async (force = false) => {
      if (reloading) return;
      const now = Date.now();
      if (!force && now - lastCheckedAt < MIN_CHECK_INTERVAL_MS) return;
      lastCheckedAt = now;

      const updated = await checkForWebUpdate({ currentSrc: current });
      if (updated && !reloading) {
        reloading = true;
        onBeforeReload?.();
        window.location.reload();
      }
    };

    const onVisibilityChange = () => {
      if (document.visibilityState === 'visible') {
        void checkAndReload(false);
      }
    };
    const onFocus = () => {
      void checkAndReload(false);
    };

    document.addEventListener('visibilitychange', onVisibilityChange);
    window.addEventListener('focus', onFocus);
    const interval = window.setInterval(() => {
      if (document.visibilityState === 'visible') {
        void checkAndReload(false);
      }
    }, PERIODIC_CHECK_MS);

    return () => {
      document.removeEventListener('visibilitychange', onVisibilityChange);
      window.removeEventListener('focus', onFocus);
      window.clearInterval(interval);
    };
  }, [onBeforeReload]);
}
