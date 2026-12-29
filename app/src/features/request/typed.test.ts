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

describe('reading text pasted into the command palette', () => {
  it.each([
    ['https://api.test/users?page=2', 'GET', 'https://api.test/users?page=2', true],
    [':3000/users', 'GET', 'http://localhost:3000/users', true],
    ['localhost:8080', 'GET', 'http://localhost:8080', true],
    ['post {{host}}/users', 'POST', '{{host}}/users', true],
    ['api.example.com/v1', 'GET', 'api.example.com/v1', true],
    ['readme.md', 'GET', 'readme.md', false],
    ['http://a.test/tim?q=áo dài', 'GET', 'http://a.test/tim?q=áo dài', true],
  ])('%s is an address', (text, method, url, sure) => {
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
  ])('%s is not an address', (text) => {
    expect(addressIn(text)).toBeNull();
  });

  it('creating a request from an address puts params in their table', async () => {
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

describe('a cURL command pasted into the command palette', () => {
  const doc = blankRequest({ method: 'POST', url: 'https://la.test/users' });

  it("becomes a request beside the open one, without sending the collection's token there", async () => {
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

  it('more than can open at once offers a collection', async () => {
    fakeEngine({ 'curl.parse': () => ({ requests: Array(11).fill(doc), notes: [] }) });
    expect(await read('curl', 'curl la.test; curl la.test')).toMatchObject({
      title: 'Import 11 requests from the cURL command',
    });
  });

  it('an unreadable one says why and cannot be chosen', async () => {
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
