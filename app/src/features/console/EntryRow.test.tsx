import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';
import type { ConsoleEntry } from '@/engine/api';
import { fillWorld } from '../../../tests/world';
import { EntryRow } from './EntryRow';

const failed: ConsoleEntry = {
  id: 1,
  at: 0,
  send: 'lan-1',
  item: null,
  name: 'Danh sách sách',
  body: {
    type: 'scriptError',
    problem: {
      phase: 'afterResponse',
      owner: 'Sách',
      ownerId: null,
      line: 3,
      name: 'TypeError',
      message: 'x is not a function',
      stack: 'at script:3:1',
    },
  },
};

afterEach(() => window.getSelection()?.removeAllRanges());

test('bấm vào chữ của dòng nào là mở chi tiết của dòng đó', async () => {
  fillWorld();
  const onToggle = vi.fn();
  render(<EntryRow entry={failed} open={false} onToggle={onToggle} />);
  await userEvent.click(screen.getByText(/x is not a function/));
  expect(onToggle).toHaveBeenCalledOnce();
  await userEvent.click(screen.getByRole('button', { name: 'Chi tiết' }));
  expect(onToggle).toHaveBeenCalledTimes(2);
});

test('đang bôi đen chữ để chép thì không mở', async () => {
  fillWorld();
  const onToggle = vi.fn();
  render(<EntryRow entry={failed} open={false} onToggle={onToggle} />);
  const text = screen.getByText(/x is not a function/);
  window.getSelection()?.selectAllChildren(text);
  text.click();
  expect(onToggle).not.toHaveBeenCalled();
});
