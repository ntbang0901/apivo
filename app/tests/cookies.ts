import type { CookieView } from '@/engine/api';

/** A session cookie, only sent to exactly its own domain. */
export const cookieOf = (
  domain: string,
  name: string,
  change: Partial<CookieView> = {},
): CookieView => ({
  name,
  value: `gia-tri-${name}`,
  domain,
  hostOnly: true,
  path: '/',
  expires: null,
  secure: false,
  httpOnly: false,
  sameSite: null,
  created: 0,
  ...change,
});
