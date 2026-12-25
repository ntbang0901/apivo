import type { HopView } from '@/engine/api';

export interface SetCookie {
  name: string;
  value: string;
  domain: string;
  path: string;
  /** Như server ghi. Trống là cookie hết khi đóng phiên. */
  expires: string;
  httpOnly: boolean;
  secure: boolean;
  sameSite: string;
  /** Vì sao kho cookie không nhận. */
  refused: string | null;
}

/** Cookie đặt trong mọi lượt đi về, kể cả lượt chuyển hướng. */
export function cookiesFrom(hops: HopView[]): SetCookie[] {
  const found = new Map<string, SetCookie>();
  for (const { url, response, refusedCookies } of hops) {
    const headers = response?.headers ?? [];
    for (const { value } of headers.filter(({ name }) => /^set-cookie$/i.test(name))) {
      const cookie = parse(value, url);
      cookie.refused = refusedCookies.find(({ name }) => name === cookie.name)?.reason ?? null;
      const key = `${cookie.name} ${cookie.domain} ${cookie.path}`;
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

function parse(text: string, url: string): SetCookie {
  const [first = '', ...rest] = text.split(';');
  const [name, value] = splitAt(first);
  const given = new Map(
    rest.map((part) => {
      const [key, setting] = splitAt(part);
      return [key.toLowerCase(), setting] as const;
    }),
  );
  const { hostname, pathname } = URL.canParse(url) ? new URL(url) : { hostname: '', pathname: '/' };
  const age = given.get('max-age');
  return {
    name,
    value,
    domain: given.get('domain')?.replace(/^\./, '') || hostname,
    path: given.get('path') || pathname.slice(0, pathname.lastIndexOf('/')) || '/',
    expires: age ? `Max-Age=${age}` : (given.get('expires') ?? ''),
    httpOnly: given.has('httponly'),
    secure: given.has('secure'),
    sameSite: given.get('samesite') ?? '',
    refused: null,
  };
}
