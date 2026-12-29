import type { HopView } from '@/engine/api';

export interface SetCookie {
  name: string;
  value: string;
  domain: string;
  path: string;
  /** `null` is a session cookie. */
  expiresAt: number | null;
  httpOnly: boolean;
  secure: boolean;
  sameSite: string;
  /** Why the cookie store rejected it. */
  refused: string | null;
  /** Several cookies share a name and only some were rejected, so it is not certain this one was. */
  isUnsure: boolean;
}

/** Cookies set in every round trip, redirects included. */
export function cookiesFrom(hops: HopView[]): SetCookie[] {
  const found = new Map<string, SetCookie>();
  for (const { url, response, refusedCookies, timings } of hops) {
    const headers = response?.headers.filter(({ name }) => /^set-cookie$/i.test(name)) ?? [];
    const cookies = headers.map(({ value }) =>
      parse(value, url, timings.startedAt + timings.total),
    );
    for (const cookie of cookies) {
      const sameName = <T extends { name: string }>(list: T[]) =>
        list.filter(({ name }) => name === cookie.name);
      const refusals = sameName(refusedCookies);
      const twins = sameName(cookies);
      cookie.isUnsure = refusals.length > 0 && refusals.length < twins.length;
      cookie.refused = refusals[cookie.isUnsure ? 0 : twins.indexOf(cookie)]?.reason ?? null;
      const key = `${cookie.name} ${cookie.domain} ${cookie.path} ${cookie.refused ?? ''}`;
      found.delete(key);
      found.set(key, cookie);
    }
  }
  return [...found.values()];
}

const splitAt = (text: string): [string, string] => {
  const at = text.indexOf('=');
  return at < 0 ? [text.trim(), ''] : [text.slice(0, at).trim(), text.slice(at + 1).trim()];
};

/** The farthest date JavaScript can represent. */
const LAST_DAY = 8.64e15;

/** A malformed value is ignored, as browsers do. */
function expiry(maxAge: string | undefined, expires: string | undefined, receivedAt: number) {
  if (/^-?\d+$/.test(maxAge ?? '')) return Math.min(receivedAt + Number(maxAge) * 1000, LAST_DAY);
  const date = Date.parse(expires ?? '');
  return Number.isNaN(date) ? null : date;
}

function parse(text: string, url: string, receivedAt: number): SetCookie {
  const [first = '', ...rest] = text.split(';');
  const [name, value] = splitAt(first);
  const given = new Map(
    rest.map((part) => {
      const [key, setting] = splitAt(part);
      return [key.toLowerCase(), setting] as const;
    }),
  );
  const { hostname, pathname } = URL.canParse(url) ? new URL(url) : { hostname: '', pathname: '/' };
  const path = given.get('path') ?? '';
  return {
    name,
    value,
    domain: given.get('domain')?.replace(/^\./, '') || hostname,
    path: path.startsWith('/') ? path : pathname.slice(0, pathname.lastIndexOf('/')) || '/',
    expiresAt: expiry(given.get('max-age'), given.get('expires'), receivedAt),
    httpOnly: given.has('httponly'),
    secure: given.has('secure'),
    sameSite: given.get('samesite') ?? '',
    refused: null,
    isUnsure: false,
  };
}
