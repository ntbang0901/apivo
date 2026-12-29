import { create } from 'zustand';
import { openTab } from '@/state/tabs';

/** The domain shown in the cookie store. `null` is the first in the list. */
export const useCookieDomain = create<{ domain: string | null }>(() => ({ domain: null }));

/**
 * The domain as written in the store: lowercase, accented letters as `xn--`, IPv6 without square brackets.
 */
export function domainOf(url: string): string | null {
  return URL.canParse(url) ? new URL(url).hostname.replace(/^\[|\]$/g, '') : null;
}

/** Opens the cookie store, straight to the domain of `host` if it has one. */
export function openCookies(host?: string): void {
  if (host) useCookieDomain.setState({ domain: host });
  openTab({ type: 'cookies', id: 'jar' });
}
