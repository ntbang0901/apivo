import { beforeEach, describe, expect, it, vi } from 'vitest';
import { EngineError } from '@/engine/client';
import { blankCollection, blankRequest, blankSettings } from '@/state/blank';
import { useDocs } from '@/state/docs';
import * as tabs from '@/state/tabs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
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
    expect(row?.title).toBe('Create request GET https://api.test/users/:id?page=2');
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
});

describe('lệnh cURL dán vào bảng lệnh', () => {
  const doc = blankRequest({ method: 'POST', url: 'https://la.test/users' });

  it('thành request cạnh thứ đang mở, nhưng không gửi token của collection tới đó', async () => {
    fakeEngine({
      'curl.parse': () => ({ requests: [doc], notes: [] }),
      'item.lineage': () => [
        {
          id: 'shop',
          kind: 'collection',
          name: 'Cửa hàng',
          headers: [],
          auth: { type: 'bearer', token: '{{token}}' },
          scripts: { beforeRequest: '', afterResponse: '' },
          checks: [],
          settings: blankSettings(),
        },
      ],
    });
    fillWorld([{ id: 'shop', doc: { kind: 'collection', ...blankCollection('Cửa hàng') } }]);
    tabs.useTabs.setState({ active: { type: 'item', id: 'shop' } });
    const row = await read('curl', '$ curl -X POST https://la.test/users');
    expect(row).toMatchObject({
      title: 'Create a request from the cURL command',
      detail: 'POST https://la.test/users',
      first: true,
    });
    await row?.run?.();
    const [made] = Object.values(useDocs.getState().docs);
    expect(made?.parent).toBe('shop');
    expect(made?.doc).toMatchObject({ method: 'POST', url: doc.url, auth: { type: 'none' } });
  });

  it('nhiều hơn số tab mở được một lần thì mời đưa vào một collection', async () => {
    fakeEngine({ 'curl.parse': () => ({ requests: Array(11).fill(doc), notes: [] }) });
    expect(await read('curl', 'curl la.test; curl la.test')).toMatchObject({
      title: 'Import 11 requests from the cURL command',
    });
  });

  it('đọc không được thì nói lý do và không chọn được', async () => {
    fakeEngine({
      'curl.parse': () => {
        throw new EngineError({ code: 'invalid', message: 'thiếu dấu nháy đóng', detail: null });
      },
    });
    const row = await read('curl', "curl 'https://api.test");
    expect(row?.detail).toBe('Thiếu dấu nháy đóng');
    expect(row?.run).toBeUndefined();
  });
});
