import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { useSession } from '@/state/session';
import { ToastHost } from '@/ui/toast';
import { opened } from '../../../tests/workspaces';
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
  act(() => useSession.setState({ workspace: opened('khac') }));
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

const pressUndo = () => userEvent.keyboard('{Control>}z{/Control}{Meta>}z{/Meta}');

test('phím hoàn tác làm ngược được cả khi không đứng ở cây, chữ đang gõ thì để yên', async () => {
  const undo = vi.fn();
  render(
    <>
      <input aria-label="ô gõ" />
      {/* biome-ignore lint/a11y/useSemanticElements: giống vùng chữ chỉ đọc của khung response */}
      <div role="textbox" tabIndex={0} contentEditable aria-readonly="true" aria-label="chỉ đọc" />
    </>,
  );
  act(() => undoable('Đã xóa', undo, { quiet: true }));
  await userEvent.click(screen.getByRole('textbox', { name: 'ô gõ' }));
  await act(pressUndo);
  expect(undo).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole('textbox', { name: 'chỉ đọc' }));
  await act(pressUndo);
  expect(undo).toHaveBeenCalledTimes(1);
});

test('không có gì để hoàn tác thì phím được để yên', async () => {
  render(<ToastHost />);
  const event = new KeyboardEvent('keydown', {
    key: 'z',
    code: 'KeyZ',
    ctrlKey: true,
    metaKey: true,
    bubbles: true,
    cancelable: true,
  });
  act(() => void document.body.dispatchEvent(event));
  expect(event.defaultPrevented).toBe(false);
});
