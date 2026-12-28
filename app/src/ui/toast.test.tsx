import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { closeActions, ToastHost, toast, toastError } from './toast';

beforeEach(() => vi.useFakeTimers({ shouldAdvanceTime: true }));
afterEach(async () => {
  // A notice from the previous test still counting down would spill into the next one.
  await act(() => vi.advanceTimersByTimeAsync(60_000));
  vi.useRealTimers();
});

// Error notices are announced by their own region, so the visible copy is hidden from the a11y tree.
const boxes = () => screen.queryAllByRole('button', { name: 'Close', hidden: true });

it('identical notices share one box with a count and restart its timer', async () => {
  render(<ToastHost />);
  act(() => toastError('Chưa lưu được', new Error('đĩa đầy')));
  await act(() => vi.advanceTimersByTimeAsync(10_000));
  act(() => toastError('Chưa lưu được', new Error('đĩa đầy')));
  act(() => toastError('Chưa lưu được', new Error('đĩa đầy')));
  expect(boxes()).toHaveLength(1);
  expect(screen.getByText('×3')).toBeVisible();
  await act(() => vi.advanceTimersByTimeAsync(10_000));
  expect(boxes()).toHaveLength(1);
  await act(() => vi.advanceTimersByTimeAsync(3_000));
  expect(boxes()).toHaveLength(0);
  act(() => toastError('Chưa lưu được', new Error('đĩa đầy')));
  expect(screen.queryByText(/×/)).toBeNull();
});

it('notices that differ in text or in what their button does stay apart', async () => {
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTimeAsync });
  render(<ToastHost />);
  const restored: string[] = [];
  act(() => {
    toast('Đã xóa', { action: { label: 'Hoàn tác', run: () => restored.push('a') } });
    toast('Đã xóa', { action: { label: 'Hoàn tác', run: () => restored.push('b') } });
    toast('Đã lưu', { kind: 'ok' });
    toast('Đã lưu', { description: 'vào Collection' });
  });
  expect(boxes()).toHaveLength(4);
  expect(screen.queryByText(/×/)).toBeNull();
  for (const button of screen.getAllByRole('button', { name: 'Hoàn tác' }))
    await user.click(button);
  expect(restored.sort()).toEqual(['a', 'b']);
  act(() => closeActions());
});

it('notices whose button does the same thing are still merged', () => {
  render(<ToastHost />);
  const run = () => {};
  act(() => {
    toast('Có bản mới', { action: { label: 'View', run } });
    toast('Có bản mới', { action: { label: 'View', run } });
  });
  expect(screen.getByText('×2')).toBeVisible();
  expect(screen.getAllByRole('button', { name: 'View' })).toHaveLength(1);
});
