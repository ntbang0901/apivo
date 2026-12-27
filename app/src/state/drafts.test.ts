import { renderHook } from '@testing-library/react';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { setLanguage } from '@/i18n';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { blankRequest } from './blank';
import { detachDoc, docOf, editDoc, newRequest, placeDoc } from './docs';
import { tailName, useDrafts } from './drafts';

beforeEach(() => fillWorld());

test('danh sách nháp chỉ có bản đã gõ gì đó, lấy tên theo địa chỉ khi chưa đặt', () => {
  fakeEngine();
  const { result } = renderHook(() => useDrafts());
  let id = '';
  act(() => {
    id = newRequest();
  });
  expect(result.current).toEqual([]);
  act(() => editDoc<'request'>(id, { url: 'https://a.test/books', method: 'POST' }));
  expect(result.current).toMatchObject([{ id, name: '/books', method: 'POST' }]);
});

test('bản mở ra từ lịch sử chỉ thành nháp khi đã được sửa', () => {
  fakeEngine();
  const { result } = renderHook(() => useDrafts());
  let id = '';
  act(() => {
    id = newRequest({ url: 'https://a.test/cu' }, null, { copied: true });
  });
  expect(result.current).toEqual([]);
  act(() => editDoc<'request'>(id, { url: 'https://a.test/moi' }));
  expect(result.current).toMatchObject([{ id, name: '/moi' }]);
});

test('đổi ngôn ngữ thì nháp chưa đặt tên vẫn là chưa đặt tên', () => {
  fakeEngine();
  const { result } = renderHook(() => useDrafts());
  let id = '';
  act(() => {
    id = newRequest();
  });
  setLanguage('en');
  try {
    // Gõ rồi xóa để danh sách được tính lại sau khi đổi ngôn ngữ.
    act(() => editDoc<'request'>(id, { url: 'https://a.test/books' }));
    expect(result.current).toMatchObject([{ id, name: '/books' }]);
    act(() => editDoc<'request'>(id, { url: '' }));
    expect(result.current).toEqual([]);
  } finally {
    setLanguage('vi');
  }
});

test('gõ vào chỗ khác của nháp thì danh sách không phải vẽ lại', () => {
  fakeEngine();
  const { result } = renderHook(() => useDrafts());
  act(() => void newRequest({ url: 'https://a.test' }));
  const before = result.current;
  act(() => editDoc<'request'>(before[0]?.id ?? '', { description: 'ghi chú' }));
  expect(result.current).toBe(before);
});

test('request tách khỏi file hay lưu thành bản khác thì không còn theo bản gốc nào', async () => {
  const { paramsOf } = fakeEngine({ 'item.create': () => ({ id: 'moi' }) });
  const link = { to: 'goc', own: [] };
  fillWorld([{ id: 'a', open: true, doc: { kind: 'request', ...blankRequest(), link } }]);
  await placeDoc('a', { parent: 'c' }, 'Bản khác');
  expect(paramsOf('item.create')[0]?.doc).not.toHaveProperty('link');

  fillWorld([{ id: 'a', open: true, doc: { kind: 'request', ...blankRequest(), link } }]);
  detachDoc('a');
  expect(docOf('a')?.doc).not.toHaveProperty('link');
});

test.each([
  ['https://a.test/orders/add', 'add'],
  ['https://a.test/orders/12', 'orders/12'],
  ['https://a.test/books/12?page=1', 'books/12'],
  ['{{host}}/users/{{userId}}', 'users/{{userId}}'],
  ['{{host}}/users/:id', 'users/:id'],
  [
    '{{host}}/don-hang/5f2b9c1a-7d3e-4a11-9c55-0b1f2e3d4c5b',
    'don-hang/5f2b9c1a-7d3e-4a11-9c55-0b1f2e3d4c5b',
  ],
  ['{{host}}/files/a1b2c3d4e5', 'files/a1b2c3d4e5'],
  ['https://a.test/sách/thêm-mới/', 'thêm-mới'],
  ['https://a.test/api/v2', 'v2'],
  ['https://a.test', 'a.test'],
  ['{{host}}', '{{host}}'],
  ['localhost:8080/?q=1', 'localhost:8080'],
  ['/12', '12'],
])('tab của request chưa đặt tên ở %s ghi %s', (url, shown) => {
  expect(tailName(url)).toBe(shown);
});

test('địa chỉ trống thì tab không có đoạn nào để ghi', () => {
  expect(tailName('  ')).toBe('');
});
