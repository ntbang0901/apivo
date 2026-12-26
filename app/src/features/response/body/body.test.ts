import { act, renderHook, waitFor } from '@testing-library/react';
import { expect, test, vi } from 'vitest';
import type { ResponseView, SendReport, ViewInfo } from '@/engine/api';
import { platform } from '@/platform';
import { fakeEngine } from '../../../../tests/engine';
import { BodyText } from './bodyText';
import { headOf, saveMenu } from './save';
import { useBody, type Wanted } from './useBody';

test('chữ dài được chia phần mà không tách đôi emoji hay dấu xuống dòng của Windows', async () => {
  const half = 'a'.repeat(1024 * 1024 - 1);
  for (const pair of ['🦗', '\r\n']) {
    const text = `${half}${pair}hết`;
    const body = BodyText.of('k', text);
    expect(await body.first(9)).toEqual([half + pair, 'hết']);
    expect(await body.whole()).toBe(text);
  }
  expect(BodyText.of('k', '')).toMatchObject({ parts: 0, length: 0 });
});

test('phần đọc hỏng thì lần sau đọc lại được', async () => {
  let isBroken = true;
  const { calls } = fakeEngine({
    'response.part': ({ index }) => {
      if (isBroken) throw new Error('đứt');
      return `phần ${index}`;
    },
  });
  const view = { id: 'a', contentType: '', jsonFirst: false };
  const body = BodyText.ofView('k', view, { parts: 1, length: 6 } as never);
  await expect(body.whole()).rejects.toThrow('đứt');
  isBroken = false;
  expect(await body.whole()).toBe('phần 0');
  expect(await body.part(0)).toBe('phần 0');
  expect(calls).toHaveLength(2);
});

test('header trùng với biến bí mật bị che khi ghi cả response ra file', () => {
  const header = (name: string, value: string, secret: boolean) => ({ name, value, secret });
  const response = {
    version: 'HTTP/2',
    status: 200,
    reason: '',
    headers: [header('X-Id', 'b7', false), header('X-Token', 'rat-kin', true)],
  } as unknown as ResponseView;
  const { head, hidden } = headOf(response);
  expect(head).toBe('HTTP/2 200\r\nX-Id: b7\r\nX-Token: ••••••••\r\n\r\n');
  expect(hidden).toBe(true);
});

test('response mới không đọc được thì không để lại body của response cũ', async () => {
  fakeEngine({
    'response.view': ({ view }) => {
      if (view.id === 'mới') throw new Error('đã bị dọn');
      return { kind: 'text', parts: 0, length: 0, results: null } as never;
    },
  });
  const wanted = (id: string) => ({
    view: { id, contentType: '', jsonFirst: false },
    xpath: null,
  });
  const { result, rerender } = renderHook(({ id }) => useBody(wanted(id)), {
    initialProps: { id: 'cũ' },
  });
  await waitFor(() => expect(result.current.body).not.toBeNull());
  rerender({ id: 'mới' });
  await waitFor(() => expect(result.current.problem).not.toBeNull());
  expect(result.current.body).toBeNull();
});

test('quay về cách nhìn cũ trước khi cách kia đọc xong thì không còn báo đang đọc', async () => {
  fakeEngine({
    'response.view': ({ view }) =>
      view.indent === undefined
        ? new Promise(() => {})
        : ({ kind: 'text', parts: 0, length: 0, results: null } as never),
  });
  const pretty = { id: 'quay về', contentType: '', jsonFirst: false, indent: '  ' };
  const { indent: _, ...raw } = pretty;
  const { result, rerender } = renderHook(({ view }) => useBody({ view, xpath: null }), {
    initialProps: { view: pretty as Wanted['view'] },
  });
  await waitFor(() => expect(result.current.body).not.toBeNull());
  rerender({ view: raw });
  await waitFor(() => expect(result.current.isLoading).toBe(true));
  rerender({ view: pretty });
  expect(result.current.isLoading).toBe(false);
});

test('đọc hỏng thì thử lại được mà không phải đổi gì', async () => {
  let isLost = true;
  fakeEngine({
    'response.view': () => {
      if (isLost) throw new Error('mất liên lạc');
      return { kind: 'text', parts: 0, length: 0, results: null } as never;
    },
  });
  const wanted = { view: { id: 'thử lại', contentType: '', jsonFirst: false }, xpath: null };
  const { result } = renderHook(() => useBody(wanted));
  await waitFor(() => expect(result.current.problem).not.toBeNull());
  isLost = false;
  act(() => result.current.retry());
  await waitFor(() => expect(result.current.body).not.toBeNull());
  expect(result.current.problem).toBeNull();
});

test('nhiều kết quả jq được lưu mỗi kết quả một dòng, một kết quả thì lưu như đang thấy', async () => {
  const engine = fakeEngine();
  const pick = vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/tmp/x');
  const report = { id: 'r', hops: [{ url: 'http://a.vn/sach' }] } as unknown as SendReport;
  const view = {
    id: 'r',
    contentType: '',
    jsonFirst: false,
    indent: '  ',
    filter: { language: 'jq' as const, text: '.[]' },
  };
  const saved = async (results: number) => {
    const body = {
      wanted: { view, xpath: null },
      info: { pretty: true } as ViewInfo,
      text: BodyText.of('k', ''),
      results,
      isFromView: true,
      isPlain: false,
    };
    const item = saveMenu(report, { headers: [] } as unknown as ResponseView, body)[1];
    if (item && typeof item === 'object' && 'onSelect' in item) item.onSelect();
    await waitFor(() => expect(engine.paramsOf('response.save').length).toBe(results));
    return {
      name: pick.mock.lastCall?.[0].name?.split('.').at(-1),
      indent: engine.paramsOf('response.save').at(-1)?.view?.indent,
    };
  };
  expect(await saved(1)).toEqual({ name: 'json', indent: '  ' });
  expect(await saved(2)).toEqual({ name: 'jsonl', indent: undefined });
});
