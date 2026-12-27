import { renderHook, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { usePlayable } from './usePlayable';

const agent = (text: string) => vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(text);
const LINUX = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15';

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('trên Linux thì đọc cả file rồi mới đưa cho trình phát, xong thì trả lại bộ nhớ', async () => {
  agent(LINUX);
  const fetch = vi.fn(async () => new Response('RIFF'));
  vi.stubGlobal('fetch', fetch);
  URL.createObjectURL = vi.fn(() => 'blob:a');
  URL.revokeObjectURL = vi.fn();
  const fail = vi.fn();
  const { result, unmount } = renderHook(() => usePlayable('s1blob://localhost/a', fail));
  expect(result.current).toBeUndefined();
  await waitFor(() => expect(result.current).toBe('blob:a'));
  expect(fetch).toHaveBeenCalledOnce();
  unmount();
  expect(URL.revokeObjectURL).toHaveBeenCalledWith('blob:a');
  expect(fail).not.toHaveBeenCalled();
});

it('đọc không được thì báo là không phát được', async () => {
  agent(LINUX);
  vi.stubGlobal('fetch', async () => new Response('', { status: 404 }));
  const fail = vi.fn();
  renderHook(() => usePlayable('s1blob://localhost/a', fail));
  await waitFor(() => expect(fail).toHaveBeenCalledOnce());
});

it('nơi khác thì trình phát tự đọc từng đoạn', () => {
  agent('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15');
  const { result } = renderHook(() => usePlayable('s1blob://localhost/a', vi.fn()));
  expect(result.current).toBe('s1blob://localhost/a');
});
