import { describe, expect, it } from 'vitest';
import type { ConsoleBody, ConsoleEntry, HopView } from '@/engine/api';
import { isShown, textOf } from './entries';

const entry = (body: ConsoleBody, name: string | null = 'Đăng nhập'): ConsoleEntry => ({
  id: 1,
  at: 0,
  send: 's',
  item: 'r',
  name,
  body,
});
const log = (level: 'log' | 'info' | 'warn' | 'error' | 'debug', ...values: unknown[]) =>
  entry({ type: 'log', level, values } as ConsoleBody);
const hop = (extra: Partial<HopView> = {}) =>
  ({ method: 'GET', url: 'https://a.test/x', response: { status: 200 }, ...extra }) as HopView;
const traffic = (extra: Partial<Extract<ConsoleBody, { type: 'traffic' }>> = {}) =>
  entry({ type: 'traffic', source: 'request', hops: [hop()], error: null, ...extra });

describe('chữ của một dòng console', () => {
  it('giữ nguyên chữ, còn giá trị khác thì viết thành JSON', () => {
    expect(textOf(log('log', 'mã', 12, { a: [1, null] }, true))).toBe('mã 12 {"a":[1,null]} true');
  });

  it('một lần gửi ghi method, địa chỉ và mã của lượt cuối', () => {
    const moved = hop({ url: 'https://a.test/y', response: { status: 404 } as never });
    expect(textOf(traffic({ hops: [hop(), moved] }))).toBe('GET https://a.test/y 404');
  });

  it('không nối được thì có lý do', () => {
    const error = { code: 'ECONNREFUSED', message: 'server không nhận kết nối', hint: null };
    expect(textOf(traffic({ hops: [hop({ response: null })], error }))).toBe(
      'GET https://a.test/x server không nhận kết nối',
    );
  });
});

describe('lọc console', () => {
  const failed = traffic({ error: { code: 'E', message: 'hỏng', hint: null } });
  const cases = {
    log: log('info', 'a'),
    warn: log('warn', 'a'),
    error: log('error', 'a'),
    warning: entry({ type: 'warning', text: 'a' }),
    traffic: traffic(),
    failed,
  };
  const shown = (kind: Parameters<typeof isShown>[1]) =>
    Object.entries(cases)
      .filter(([, one]) => isShown(one, kind, ''))
      .map(([name]) => name);

  it('theo loại, lần gửi hỏng vừa là mạng vừa là lỗi', () => {
    expect(shown('all')).toHaveLength(6);
    expect(shown('error')).toEqual(['error', 'failed']);
    expect(shown('warn')).toEqual(['warn', 'warning']);
    expect(shown('log')).toEqual(['log']);
    expect(shown('network')).toEqual(['traffic', 'failed']);
  });

  it('theo chữ, không phân biệt hoa thường và dấu, tìm cả trong tên request', () => {
    expect(isShown(log('log', 'Đơn hàng'), 'all', 'don HANG')).toBe(true);
    expect(isShown(log('log', 'x'), 'all', 'dang nhap')).toBe(true);
    expect(isShown(log('log', 'x'), 'all', 'y')).toBe(false);
  });
});
