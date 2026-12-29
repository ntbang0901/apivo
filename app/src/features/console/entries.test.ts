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

describe('the text of one console line', () => {
  it('keeps strings as they are and writes other values as JSON', () => {
    expect(textOf(log('log', 'mã', 12, { a: [1, null] }, true))).toBe('mã 12 {"a":[1,null]} true');
  });

  it('errors, Maps and Sets read as in scripts, not as engine objects', () => {
    const error = { type: 'Error', name: 'TypeError', message: 'sai kiểu' };
    expect(textOf(log('error', 'hỏng', error))).toBe('hỏng TypeError: sai kiểu');
    expect(textOf(log('error', { ...error, code: 7 }))).toBe('TypeError: sai kiểu {"code":7}');
    expect(textOf(log('log', { type: 'Map', entries: [['a', 1]] }))).toBe('Map(1) [["a",1]]');
    expect(textOf(log('log', { type: 'Set', values: [1, 2] }))).toBe('Set(2) [1,2]');
    const own = { type: 'Map', entries: 3, zoom: 1 };
    expect(textOf(log('log', own))).toBe(JSON.stringify(own));
  });

  it("a send records method, address and the last round trip's status", () => {
    const moved = hop({ url: 'https://a.test/y', response: hopResponse({ status: 404 }) });
    expect(textOf(traffic({ hops: [hop(), moved] }))).toBe('GET https://a.test/y 404');
  });

  it('copying and saving keeps secrets masked', () => {
    const url = 'https://a.test/?k=rat-kin';
    expect(textOf(traffic({ hops: [hop({ url, maskedUrl: 'https://a.test/?k=****' })] }))).toBe(
      'GET https://a.test/?k=**** 200',
    );
    const printed = entry({ type: 'log', level: 'log', values: ['rat-kin'], masked: ['****'] });
    expect(textOf(printed)).toBe('****');
    expect(isShown(printed, 'all', 'rat-kin')).toBe(false);
  });

  it('a failed connection has a reason', () => {
    const error = failure('server không nhận kết nối');
    expect(textOf(traffic({ hops: [hop({ response: null })], error }))).toBe(
      'GET https://a.test/x server không nhận kết nối',
    );
  });
});

describe('filtering the console', () => {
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

  it('by type, a failed send is both network and error', () => {
    expect(shown('all')).toHaveLength(6);
    expect(shown('error')).toEqual(['error', 'failed']);
    expect(shown('warn')).toEqual(['warn', 'warning']);
    expect(shown('log')).toEqual(['log']);
    expect(shown('network')).toEqual(['traffic', 'failed']);
  });

  it('by text, ignoring case and accents, including the request name', () => {
    expect(isShown(log('log', 'Đơn hàng'), 'all', 'don HANG')).toBe(true);
    expect(isShown(log('log', 'x'), 'all', 'dang nhap')).toBe(true);
    expect(isShown(log('log', 'x'), 'all', 'y')).toBe(false);
  });
});

describe('grouping lines', () => {
  it('identical lines next to each other become one, with a count', () => {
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

  it('two network round trips are never grouped', () => {
    expect(linesOf([traffic(), traffic()])).toHaveLength(2);
  });
});
