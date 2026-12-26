import { create } from 'zustand';
import { openTab } from '@/state/tabs';

/** Tên miền đang xem trong kho cookie. `null` là tên miền đầu danh sách. */
export const useCookieDomain = create<{ domain: string | null }>(() => ({ domain: null }));

/** Tên miền viết như trong kho: chữ thường, chữ có dấu thành `xn--`, IPv6 không có ngoặc vuông. */
export function domainOf(url: string): string | null {
  return URL.canParse(url) ? new URL(url).hostname.replace(/^\[|\]$/g, '') : null;
}

/** Mở kho cookie, tới thẳng tên miền của `host` nếu có. */
export function openCookies(host?: string): void {
  if (host) useCookieDomain.setState({ domain: host });
  openTab({ type: 'cookies', id: 'jar' });
}
