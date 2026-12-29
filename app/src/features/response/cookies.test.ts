import { describe, expect, it } from 'vitest';
import type { HopView } from '@/engine/api';
import { cookiesFrom } from './cookies';

const hop = (url: string, cookies: string[], refused: HopView['refusedCookies'] = []) =>
  ({
    url,
    response: { headers: cookies.map((value) => ({ name: 'Set-Cookie', value })) },
    refusedCookies: refused,
    timings: { startedAt: 1_000_000, total: 500 },
  }) as unknown as HopView;

describe('cookies the response sets', () => {
  it('reads name, value and attributes', () => {
    const [cookie] = cookiesFrom([
      hop('https://a.test/x/y', ['id=a=b; Path=/; Domain=.a.test; HttpOnly; Secure; SameSite=Lax']),
    ]);
    expect(cookie).toEqual({
      name: 'id',
      value: 'a=b',
      domain: 'a.test',
      path: '/',
      expiresAt: null,
      httpOnly: true,
      secure: true,
      sameSite: 'Lax',
      refused: null,
      isUnsure: false,
    });
  });

  it('without Domain and Path it takes them from the address called', () => {
    const [cookie] = cookiesFrom([hop('https://a.test/x/y?z', ['id=1'])]);
    expect(cookie).toMatchObject({ domain: 'a.test', path: '/x' });
    expect(cookiesFrom([hop('https://a.test/x', ['id=1'])])[0]?.path).toBe('/');
    expect(cookiesFrom([hop('https://a.test/x/y', ['id=1; Path=sai'])])[0]?.path).toBe('/x');
  });

  it('turns Expires and Max-Age into an expiry date, Max-Age winning', () => {
    const expires = 'Expires=Wed, 01 Jan 2020 00:00:00 GMT';
    const list = cookiesFrom([
      hop('https://a.test/', [`a=1; ${expires}`, `b=1; ${expires}; Max-Age=60`]),
    ]);
    expect(list.map(({ expiresAt }) => expiresAt)).toEqual([
      Date.UTC(2020, 0, 1),
      1_000_000 + 500 + 60_000,
    ]);
  });

  it('a far off expiry is still a date that can be shown', () => {
    const [cookie] = cookiesFrom([hop('https://a.test/', ['a=1; Max-Age=99999999999999999999'])]);
    expect(new Date(cookie?.expiresAt ?? Number.NaN).getTime()).toBe(8.64e15);
  });

  it('a malformed expiry makes a session cookie, as in browsers', () => {
    const list = cookiesFrom([
      hop('https://a.test/', ['a=1; Expires=mai sau', 'b=1; Max-Age=một giờ', 'c=1; Max-Age=']),
    ]);
    expect(list.map(({ expiresAt }) => expiresAt)).toEqual([null, null, null]);
  });

  it('a later set replaces the earlier, even across redirects', () => {
    const list = cookiesFrom([
      hop('https://a.test/', ['id=1; Path=/', 'b=2; Path=/']),
      hop('https://a.test/', ['id=3; Path=/']),
    ]);
    expect(list.map(({ name, value }) => `${name}=${value}`)).toEqual(['b=2', 'id=3']);
  });

  it('says which cookie was not accepted and why', () => {
    const [cookie] = cookiesFrom([
      hop('https://a.test/', ['id=1; Domain=b.test'], [{ name: 'id', reason: 'sai tên miền' }]),
    ]);
    expect(cookie?.refused).toBe('sai tên miền');
  });

  it('with two of the same name and only one rejected, blames neither', () => {
    const list = cookiesFrom([
      hop(
        'https://a.test/',
        ['id=1; Domain=b.test', 'id=2; Path=/'],
        [{ name: 'id', reason: 'sai tên miền' }],
      ),
    ]);
    expect(list.map(({ isUnsure }) => isUnsure)).toEqual([true, true]);
  });
});
