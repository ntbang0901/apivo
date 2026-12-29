import { renderHook } from '@testing-library/react';
import { act } from 'react';
import { beforeEach, expect, onTestFinished, test } from 'vitest';
import { setLanguage } from '@/i18n';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { blankRequest, isUnnamed } from './blank';
import { detachDoc, docOf, editDoc, newRequest, placeDoc } from './docs';
import { tailName, useDrafts } from './drafts';

beforeEach(() => fillWorld());

test('the draft list only holds ones with something typed, named by address when unnamed', () => {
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

test('one opened from history only becomes a draft once edited', () => {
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

test('after changing language an unnamed draft is still unnamed', () => {
  fakeEngine();
  const { result } = renderHook(() => useDrafts());
  let id = '';
  setLanguage('vi');
  onTestFinished(() => setLanguage('en'));
  act(() => {
    id = newRequest();
  });
  expect(docOf(id)?.doc.name).toBe('Request mới');
  setLanguage('en');
  // Types then erases so the list is recomputed after changing language.
  act(() => editDoc<'request'>(id, { url: 'https://a.test/books' }));
  expect(result.current).toMatchObject([{ id, name: '/books' }]);
  act(() => editDoc<'request'>(id, { url: '' }));
  expect(result.current).toEqual([]);
});

test.each(['New request', 'Request mới', 'New WebSocket', 'WebSocket mới'])(
  'an item saved as "%s" was never named by its user',
  (name) => expect(isUnnamed(name)).toBe(true),
);

test('typing elsewhere in a draft does not redraw the list', () => {
  fakeEngine();
  const { result } = renderHook(() => useDrafts());
  act(() => void newRequest({ url: 'https://a.test' }));
  const before = result.current;
  act(() => editDoc<'request'>(before[0]?.id ?? '', { description: 'ghi chú' }));
  expect(result.current).toBe(before);
});

test('a request detached from its file or saved as another no longer follows an original', async () => {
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
])('the tab of an unnamed request at %s reads %s', (url, shown) => {
  expect(tailName(url)).toBe(shown);
});

test('an empty address gives the tab no segment to show', () => {
  expect(tailName('  ')).toBe('');
});
