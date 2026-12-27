import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { HistoryEntry, PeekedSend } from '@/engine/api';
import { useSends } from '@/state/send';
import { fakeEngine } from '../../../tests/engine';
import { entryOf } from '../../../tests/history';
import { fillWorld } from '../../../tests/world';
import { useFeeds } from './feeds';
import { LastSend, useHasLast } from './LastSend';

const peekOf = (text: string): PeekedSend => ({
  status: 415,
  reason: 'Unsupported Media Type',
  error: null,
  elapsed: 42,
  received: 214,
  saved: true,
  text,
  more: false,
});

beforeEach(() => {
  useFeeds.setState({}, true);
  useSends.setState({ reports: {} });
  fillWorld([]);
});

const feed = (id: number) =>
  act(() =>
    useFeeds.setState({
      a: {
        filter: { item: 'a' },
        entries: [entryOf(id, { item: 'a' })],
        more: false,
        busy: false,
        ready: true,
        problem: null,
      },
    }),
  );

test('hiện đầu body của lần trước mà không tính đó là response đang xem', async () => {
  const engine = fakeEngine({ 'history.peek': () => peekOf('{\n  "lỗi": "sai kiểu"\n}') });
  feed(7);
  render(<LastSend id="a" />);
  expect(await screen.findByText('"lỗi": "sai kiểu"', { exact: false })).toBeVisible();
  expect(screen.getByText('415')).toHaveTextContent('415 Unsupported Media Type');
  expect(screen.getByText('214 B')).toBeVisible();
  expect(useSends.getState().reports).toEqual({});
  expect(engine.paramsOf('history.open')).toEqual([]);
});

test('câu trả lời của lần gửi cũ về trễ thì không hiện', async () => {
  let release: (peek: PeekedSend) => void = () => {};
  fakeEngine({
    'history.peek': ({ id }) =>
      id === 1 ? new Promise<PeekedSend>((done) => (release = done)) : peekOf('lần mới'),
  });
  feed(1);
  render(<LastSend id="a" />);
  feed(2);
  expect(await screen.findByText('lần mới')).toBeVisible();
  await act(async () => release(peekOf('lần cũ')));
  expect(screen.queryByText('lần cũ')).toBeNull();
});

test('bấm Enter trên phần đọc lướt thì mở lại lần gửi đó', async () => {
  const engine = fakeEngine({ 'history.peek': () => peekOf('abc') });
  feed(3);
  render(<LastSend id="a" />);
  const preview = await screen.findByRole('region', { name: 'Body của lần gửi gần nhất' });
  preview.focus();
  await userEvent.keyboard('{Enter}');
  await expect.poll(() => engine.paramsOf('history.open')).toEqual([{ id: 3 }]);
});

test('không đọc được thì nói lý do chứ không chờ mãi', async () => {
  fakeEngine({
    'history.peek': () => {
      throw new Error('cơ sở dữ liệu đang khóa');
    },
  });
  feed(4);
  render(<LastSend id="a" />);
  expect(await screen.findByText(/đang khóa/i)).toBeVisible();
});

test('lần gửi hỏng thì nói lý do thành một câu', async () => {
  const failed = { ...peekOf(''), status: null, error: 'server không nhận kết nối', text: null };
  fakeEngine({ 'history.peek': () => failed });
  feed(5);
  render(<LastSend id="a" />);
  expect(await screen.findByText('Server không nhận kết nối')).toBeVisible();
});

test('chưa đọc xong lịch sử thì chưa kết luận là có lần trước hay không', async () => {
  let answer: (entries: HistoryEntry[]) => void = () => {};
  fakeEngine({ 'history.list': () => new Promise((done) => (answer = done)) });
  const Say = () => String(useHasLast('mới'));
  render(<Say />);
  expect(screen.getByText('null')).toBeVisible();
  await act(async () => answer([]));
  expect(screen.getByText('false')).toBeVisible();
});

test('không đọc được lịch sử thì không giữ khung trống mãi', async () => {
  fakeEngine({
    'history.list': () => {
      throw new Error('cơ sở dữ liệu đang khóa');
    },
  });
  const Say = () => String(useHasLast('hỏng'));
  render(<Say />);
  expect(await screen.findByText('false')).toBeVisible();
});
