import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { useSession } from '@/state/session';
import { ToastHost } from '@/ui/toast';
import { undoable, undoLast } from './undo';

const button = () => screen.queryByRole('button', { name: 'Hoàn tác' });

test('hoàn tác bằng phím xong thì lời báo có nút Hoàn tác biến mất', async () => {
  render(<ToastHost />);
  const undo = vi.fn();
  act(() => undoable('Đã xóa', undo));
  await waitFor(() => expect(button()).toBeInTheDocument());
  await act(undoLast);
  expect(undo).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(button()).not.toBeInTheDocument());
});

test('sang workspace khác thì không còn nút hoàn tác việc của workspace cũ', async () => {
  render(<ToastHost />);
  const undo = vi.fn();
  act(() => undoable('Đã xóa', undo));
  await waitFor(() => expect(button()).toBeInTheDocument());
  act(() =>
    useSession.setState({
      workspace: { id: 'khac', name: 'Khác', path: '/khac', description: '' },
    }),
  );
  await waitFor(() => expect(button()).not.toBeInTheDocument());
  await act(undoLast);
  expect(undo).not.toHaveBeenCalled();
});

test('bấm nút thì làm ngược đúng một lần', async () => {
  render(<ToastHost />);
  const undo = vi.fn();
  act(() => undoable('Đã xóa', undo));
  await userEvent.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
  await act(undoLast);
  expect(undo).toHaveBeenCalledTimes(1);
});
