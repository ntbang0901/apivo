import { describe, expect, it } from 'vitest';
import type { ConsoleBody, ConsoleEntry } from '@/engine/api';
import { hop, hopResponse } from '../../../tests/report';
import { isShown, linesOf, textOf } from './entries';

const entry = (body: ConsoleBody, name: string | null = 'Đăng nhập'): ConsoleEntry => ({
  id: 1,
  at: 0,
  send: 's',
  item: 'r',
  name,
  body,
});
const log = (level: 'log' | 'info' | 'warn' | 'error' | 'debug', ...values: unknown[]) =>
  entry({ type: 'log', level, values, masked: null } as ConsoleBody);
const failure = (message: string) => ({
  kind: 'connect' as const,
  code: 'ECONNREFUSED',
  message,
  hint: null,
  barred: null,
  keystore: null,
});
const traffic = (extra: Partial<Extract<ConsoleBody, { type: 'traffic' }>> = {}) =>
  entry({ type: 'traffic', source: 'request', hops: [hop()], error: null, ...extra });

describe('chữ của một dòng console', () => {
  it('giữ nguyên chữ, còn giá trị khác thì viết thành JSON', () => {
    expect(textOf(log('log', 'mã', 12, { a: [1, null] }, true))).toBe('mã 12 {"a":[1,null]} true');
  });

  it('lỗi, Map và Set đọc như trong script chứ không như object của engine', () => {
    const error = { type: 'Error', name: 'TypeError', message: 'sai kiểu' };
    expect(textOf(log('error', 'hỏng', error))).toBe('hỏng TypeError: sai kiểu');
    expect(textOf(log('error', { ...error, code: 7 }))).toBe('TypeError: sai kiểu {"code":7}');
    expect(textOf(log('log', { type: 'Map', entries: [['a', 1]] }))).toBe('Map(1) [["a",1]]');
    expect(textOf(log('log', { type: 'Set', values: [1, 2] }))).toBe('Set(2) [1,2]');
    const own = { type: 'Map', entries: 3, zoom: 1 };
    expect(textOf(log('log', own))).toBe(JSON.stringify(own));
  });

  it('một lần gửi ghi method, địa chỉ và mã của lượt cuối', () => {
    const moved = hop({ url: 'https://a.test/y', response: hopResponse({ status: 404 }) });
    expect(textOf(traffic({ hops: [hop(), moved] }))).toBe('GET https://a.test/y 404');
  });

  it('chép và lưu ra ngoài thì bí mật vẫn được che', () => {
    const url = 'https://a.test/?k=rat-kin';
    expect(textOf(traffic({ hops: [hop({ url, maskedUrl: 'https://a.test/?k=****' })] }))).toBe(
      'GET https://a.test/?k=**** 200',
    );
    const printed = entry({ type: 'log', level: 'log', values: ['rat-kin'], masked: ['****'] });
    expect(textOf(printed)).toBe('****');
    expect(isShown(printed, 'all', 'rat-kin')).toBe(false);
  });

  it('không nối được thì có lý do', () => {
    const error = failure('server không nhận kết nối');
    expect(textOf(traffic({ hops: [hop({ response: null })], error }))).toBe(
      'GET https://a.test/x server không nhận kết nối',
    );
  });
});

describe('lọc console', () => {
  const failed = traffic({ error: failure('hỏng') });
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

describe('gộp dòng', () => {
  it('những dòng y hệt đứng liền nhau thành một, kèm số lần', () => {
    const again = { ...log('log', { a: 1 }), id: 2, at: 9 };
    const lines = linesOf([
      log('log', { a: 1 }),
      again,
      log('warn', { a: 1 }),
      log('log', { a: 1 }),
    ]);
    expect(lines.map(({ count, lastAt }) => [count, lastAt])).toEqual([
      [2, 9],
      [1, 0],
      [1, 0],
    ]);
  });

  it('hai lượt đi qua mạng không bao giờ gộp', () => {
    expect(linesOf([traffic(), traffic()])).toHaveLength(2);
  });
});
