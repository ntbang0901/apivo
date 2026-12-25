import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';
import type { ConsoleEntry } from '@/engine/api';
import { hop } from '../../../tests/report';
import { EntryRow } from './EntryRow';
import type { Line } from './entries';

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

const line = (entry: ConsoleEntry, count = 1): Line => ({ entry, count, lastAt: entry.at });

afterEach(() => window.getSelection()?.removeAllRanges());

test('bấm vào chữ của dòng nào là mở chi tiết của dòng đó', async () => {
  const onToggle = vi.fn();
  render(<EntryRow timed line={line(failed)} open={false} onToggle={onToggle} />);
  await userEvent.click(screen.getByText(/x is not a function/));
  expect(onToggle).toHaveBeenCalledOnce();
  await userEvent.click(screen.getByRole('button', { name: 'Chi tiết' }));
  expect(onToggle).toHaveBeenCalledTimes(2);
});

test('đang bôi đen chữ để chép thì không mở', async () => {
  const onToggle = vi.fn();
  render(<EntryRow timed line={line(failed)} open={false} onToggle={onToggle} />);
  const text = screen.getByText(/x is not a function/);
  window.getSelection()?.selectAllChildren(text);
  text.click();
  expect(onToggle).not.toHaveBeenCalled();
});

test('bí mật trong URL và trong thứ script in ra chỉ hiện khi bấm xem', async () => {
  const url = 'https://a.test/?token=rat-kin';
  const hops = [hop({ url, maskedUrl: 'https://a.test/?token=****' })];
  const sent: ConsoleEntry = {
    ...failed,
    body: { type: 'traffic', source: 'request', hops, error: null },
  };
  const { rerender } = render(
    <EntryRow timed line={line(sent)} open={false} onToggle={() => {}} />,
  );
  expect(document.body).not.toHaveTextContent('rat-kin');
  await userEvent.click(screen.getByRole('button', { name: 'Hiện giá trị' }));
  expect(document.body).toHaveTextContent('token=rat-kin');

  const printed: ConsoleEntry = {
    ...failed,
    body: { type: 'log', level: 'log', values: ['rat-kin'], masked: ['****'] },
  };
  rerender(<EntryRow timed key="2" line={line(printed)} open={false} onToggle={() => {}} />);
  expect(document.body).not.toHaveTextContent('rat-kin');
});

test('dòng lặp lại thì đếm, dòng rất dài thì gấp', async () => {
  const text = `${'dài '.repeat(1000)}hết`;
  const printed: ConsoleEntry = {
    ...failed,
    body: { type: 'log', level: 'log', values: [text], masked: null },
  };
  render(<EntryRow timed={false} line={line(printed, 12)} open={false} onToggle={() => {}} />);
  expect(screen.getByText('12 lần')).toBeVisible();
  expect(document.querySelector('time')).toBeNull();
  expect(document.body).not.toHaveTextContent('dài hết');
  await userEvent.click(screen.getByRole('button', { name: /Hiện hết/ }));
  expect(document.body).toHaveTextContent('dài hết');
});
