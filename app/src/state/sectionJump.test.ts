import { renderHook } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { hasSectionAt, openSectionAt, useSectionJump } from './sectionJump';

it('mở mục theo thứ tự đang hiện của đúng phần tử và đúng hàng', () => {
  const [edit, answer, other] = [vi.fn(), vi.fn(), vi.fn()];
  renderHook(() => useSectionJump('edit', 'a', ['params', 'body'], edit));
  renderHook(() => useSectionJump('answer', 'a', ['headers'], answer));
  renderHook(() => useSectionJump('edit', 'b', ['docs'], other));
  openSectionAt('edit', 'a', 1);
  openSectionAt('answer', 'a', 0);
  expect(edit).toHaveBeenCalledExactlyOnceWith('body');
  expect(answer).toHaveBeenCalledExactlyOnceWith('headers');
  expect(other).not.toHaveBeenCalled();
  expect(hasSectionAt('edit', 'a', 2)).toBe(false);
  expect(hasSectionAt('answer', 'b', 0)).toBe(false);
  expect(hasSectionAt('edit', null, 0)).toBe(false);
});

it('hàng không còn hiện thì không mở được nữa', () => {
  const { unmount } = renderHook(() => useSectionJump('edit', 'c', ['params'], vi.fn()));
  expect(hasSectionAt('edit', 'c', 0)).toBe(true);
  unmount();
  expect(hasSectionAt('edit', 'c', 0)).toBe(false);
});
