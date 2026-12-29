import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { useSession } from '@/state/session';
import { ToastHost } from '@/ui/toast';
import { opened } from '../../../tests/workspaces';
import { undoable, undoLast } from './undo';

const button = () => screen.queryByRole('button', { name: 'Undo' });

test('after undoing by keyboard the message with the Undo button disappears', async () => {
  render(<ToastHost />);
  const undo = vi.fn();
  act(() => undoable('Đã xóa', undo));
  await waitFor(() => expect(button()).toBeInTheDocument());
  await act(undoLast);
  expect(undo).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(button()).not.toBeInTheDocument());
});

test("switching workspaces removes undo buttons of the old workspace's actions", async () => {
  render(<ToastHost />);
  const undo = vi.fn();
  act(() => undoable('Đã xóa', undo));
  await waitFor(() => expect(button()).toBeInTheDocument());
  act(() => useSession.setState({ workspace: opened('khac') }));
  await waitFor(() => expect(button()).not.toBeInTheDocument());
  await act(undoLast);
  expect(undo).not.toHaveBeenCalled();
});

test('pressing the button reverses exactly once', async () => {
  render(<ToastHost />);
  const undo = vi.fn();
  act(() => undoable('Đã xóa', undo));
  await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
  await act(undoLast);
  expect(undo).toHaveBeenCalledTimes(1);
});
