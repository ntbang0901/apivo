import { describe, expect, it } from 'vitest';
import type { HopView } from '@/engine/api';
import { cookiesFrom } from './cookies';

const hop = (url: string, cookies: string[], refused: HopView['refusedCookies'] = []) =>
  ({
    url,
    response: { headers: cookies.map((value) => ({ name: 'Set-Cookie', value })) },
    refusedCookies: refused,
  }) as unknown as HopView;

describe('cookie mà response đặt', () => {
  it('đọc tên, giá trị và các thuộc tính', () => {
    const [cookie] = cookiesFrom([
      hop('https://a.test/x/y', ['id=a=b; Path=/; Domain=.a.test; HttpOnly; Secure; SameSite=Lax']),
    ]);
    expect(cookie).toEqual({
      name: 'id',
      value: 'a=b',
      domain: 'a.test',
      path: '/',
      expires: '',
      httpOnly: true,
      secure: true,
      sameSite: 'Lax',
      refused: null,
    });
  });

  it('thiếu Domain và Path thì lấy theo địa chỉ đã gọi', () => {
    const [cookie] = cookiesFrom([hop('https://a.test/x/y?z', ['id=1'])]);
    expect(cookie).toMatchObject({ domain: 'a.test', path: '/x' });
    expect(cookiesFrom([hop('https://a.test/x', ['id=1'])])[0]?.path).toBe('/');
  });

  it('Max-Age được ưu tiên hơn Expires', () => {
    const [cookie] = cookiesFrom([
      hop('https://a.test/', ['id=1; Expires=Wed, 01 Jan 2020 00:00:00 GMT; Max-Age=60']),
    ]);
    expect(cookie?.expires).toBe('Max-Age=60');
  });

  it('lần đặt sau thay lần trước, kể cả qua chuyển hướng', () => {
    const list = cookiesFrom([
      hop('https://a.test/', ['id=1; Path=/', 'b=2; Path=/']),
      hop('https://a.test/', ['id=3; Path=/']),
    ]);
    expect(list.map(({ name, value }) => `${name}=${value}`)).toEqual(['b=2', 'id=3']);
  });

  it('nói rõ cookie nào không được nhận và vì sao', () => {
    const [cookie] = cookiesFrom([
      hop('https://a.test/', ['id=1; Domain=b.test'], [{ name: 'id', reason: 'sai tên miền' }]),
    ]);
    expect(cookie?.refused).toBe('sai tên miền');
  });
});
