import { act, renderHook } from '@testing-library/react';
import { expect, test } from 'vitest';
import { openSection, showSection, useSection } from './sections';

test('chọn mục ở một tab không đổi mục của tab khác đang mở, chỉ là mặc định cho tab mới', () => {
  const first = renderHook(() => useSection('thử', 'a', 'body'));
  const second = renderHook(() => useSection('thử', 'b', 'body'));

  act(() => second.result.current[1]('network'));

  expect(first.result.current[0]).toBe('body');
  first.unmount();
  expect(renderHook(() => useSection('thử', 'a', 'body')).result.current[0]).toBe('body');
  expect(renderHook(() => useSection('thử', 'c', 'body')).result.current[0]).toBe('network');

  act(() => second.result.current[1]('headers'));
  expect(openSection('thử', 'c')).toBe('network');
});

test('chưa ai chọn mục nào thì nơi hỏi được trả lời là chưa có', () => {
  renderHook(() => useSection('trống', 'a', 'body'));
  expect(openSection('trống', 'a')).toBeUndefined();

  act(() => showSection('trống', 'b', 'headers'));
  expect(openSection('trống', 'a')).toBeUndefined();
  expect(openSection('trống', 'b')).toBe('headers');
});
