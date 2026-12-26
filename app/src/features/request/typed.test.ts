import { beforeEach, describe, expect, it, vi } from 'vitest';
import { EngineError } from '@/engine/client';
import { blankRequest } from '@/state/blank';
import * as tabs from '@/state/tabs';
import { fakeEngine } from '../../../tests/engine';
import { addressIn, paletteReaders } from './typed';

const read = (id: string, text: string) => paletteReaders.find((one) => one.id === id)?.read(text);

beforeEach(() => {
  vi.spyOn(tabs, 'openNewRequest').mockReset().mockReturnValue('new');
});

describe('đọc chữ dán vào bảng lệnh', () => {
  it.each([
    ['https://api.test/users?page=2', 'GET', 'https://api.test/users?page=2', true],
    [':3000/users', 'GET', 'http://localhost:3000/users', true],
    ['localhost:8080', 'GET', 'http://localhost:8080', true],
    ['post {{host}}/users', 'POST', '{{host}}/users', true],
    ['api.example.com/v1', 'GET', 'api.example.com/v1', true],
    ['readme.md', 'GET', 'readme.md', false],
    ['http://a.test/tim?q=áo dài', 'GET', 'http://a.test/tim?q=áo dài', true],
  ])('%s là một địa chỉ', (text, method, url, sure) => {
    expect(addressIn(text)).toEqual({ method, url, sure });
  });

  it.each([
    'danh sách',
    'users',
    '1.5',
    ':id',
    'https://',
    'xem api.test nhé',
    'https://a.test nhé',
  ])('%s không phải địa chỉ', (text) => {
    expect(addressIn(text)).toBeNull();
  });

  it('tạo request từ địa chỉ thì các param vào đúng bảng', async () => {
    const row = await read('address', 'https://api.test/users/:id?page=2');
    expect(row?.title).toBe('Tạo request GET https://api.test/users/:id?page=2');
    row?.run?.();
    expect(tabs.openNewRequest).toHaveBeenCalledWith(
      expect.objectContaining({
        url: 'https://api.test/users/:id',
        params: [expect.objectContaining({ name: 'page', value: '2' })],
        pathParams: [expect.objectContaining({ name: 'id' })],
      }),
      null,
    );
  });

  it('lệnh cURL đọc được thì tạo request, đọc không được thì nói lý do', async () => {
    const doc = blankRequest({ method: 'POST', url: 'https://api.test/users' });
    fakeEngine({ 'curl.parse': () => ({ requests: [doc], notes: [] }) } as never);
    const row = await read('curl', 'curl -X POST https://api.test/users');
    expect(row).toMatchObject({
      title: 'Tạo request từ lệnh cURL',
      detail: 'POST https://api.test/users',
      first: true,
    });
    row?.run?.();
    expect(tabs.openNewRequest).toHaveBeenCalledWith(doc, null);

    const fail = (message: string) => () => {
      throw new EngineError({ code: 'invalid', message, detail: null });
    };
    fakeEngine({ 'curl.parse': fail('thiếu dấu nháy đóng') } as never);
    const bad = await read('curl', "curl 'https://api.test");
    expect(bad?.detail).toBe('Thiếu dấu nháy đóng');
    expect(bad?.run).toBeUndefined();

    fakeEngine({ 'curl.parse': fail('không có phương thức curl.parse') } as never);
    expect(await read('curl', 'curl https://api.test')).toBeNull();
  });
});
