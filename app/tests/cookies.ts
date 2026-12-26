import type { CookieView } from '@/engine/api';

/** Một cookie của phiên, chỉ gửi cho đúng tên miền của nó. */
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
