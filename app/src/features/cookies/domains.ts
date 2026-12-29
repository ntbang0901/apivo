import type { CookieSlot, CookieView } from '@/engine/api';
import { fold } from '@/search/match';

/** The cookies of one domain, by name. */
export interface Domain {
  name: string;
  cookies: CookieView[];
}

const byName = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' }).compare;

/** Grouped by domain. The search text matches a domain or the name of one of its cookies. */
export function domainsOf(cookies: CookieView[], query = ''): Domain[] {
  const groups = new Map<string, CookieView[]>();
  for (const cookie of cookies) {
    const group = groups.get(cookie.domain);
    if (group) group.push(cookie);
    else groups.set(cookie.domain, [cookie]);
  }
  const word = fold(query.trim());
  const has = (text: string) => fold(text).includes(word);
  return [...groups]
    .map(([name, list]) => ({
      name,
      cookies: list.toSorted((a, b) => byName(a.name, b.name) || byName(a.path, b.path)),
    }))
    .filter(({ name, cookies }) => !word || has(name) || cookies.some((one) => has(one.name)))
    .toSorted((a, b) => byName(a.name, b.name));
}

/** The domain in the store that applies to `host`: itself, or the closest parent that has cookies. */
export function domainFor(host: string, domains: Domain[]): string {
  const parents = domains.filter(({ name }) => host === name || host.endsWith(`.${name}`));
  return parents.toSorted((a, b) => b.name.length - a.name.length)[0]?.name ?? host;
}

export const isExpired = ({ expires }: CookieView, now: number): boolean =>
  expires !== null && expires <= now;

/** The `Cookie` header content, without expired cookies since they are no longer sent. */
export const headerOf = (cookies: CookieView[], now: number): string =>
  cookies
    .filter((cookie) => !isExpired(cookie, now))
    .map(({ name, value }) => (name ? `${name}=${value}` : value))
    .join('; ');

export const slotOf = ({ name, domain, path }: CookieSlot): CookieSlot => ({ name, domain, path });
export const keyOf = ({ name, domain, path }: CookieSlot): string =>
  [domain, path, name].join('\n');

const two = (value: number) => String(value).padStart(2, '0');

/** The form the browser's date picker reads, in local time. */
export function toInputTime(at: number): string {
  const date = new Date(at);
  const year = date.getFullYear();
  if (Number.isNaN(year) || year > 9999) return '';
  const day = `${String(year).padStart(4, '0')}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
  return `${day}T${two(date.getHours())}:${two(date.getMinutes())}`;
}

export function fromInputTime(text: string): number | null {
  const at = new Date(text).getTime();
  return Number.isNaN(at) ? null : at;
}
