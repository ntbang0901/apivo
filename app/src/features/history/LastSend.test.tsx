import { act, render, screen } from '@testing-library/react';
import { beforeEach, expect, test } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { blankRequest } from '@/state/blank';
import { showReport, useSends } from '@/state/send';
import { fakeEngine } from '../../../tests/engine';
import { entryOf, reportOf, sentOf } from '../../../tests/history';
import { fillWorld } from '../../../tests/world';
import { useFeeds } from './feeds';
import { LastSend, useHasLast } from './LastSend';
import { useViewings, viewingOf } from './viewing';

beforeEach(() => {
  useFeeds.setState({}, true);
  useViewings.setState({}, true);
  useSends.setState({ sending: {}, reports: {} });
  fillWorld([
    { id: 'a', open: true, doc: { kind: 'request', ...blankRequest({ name: 'Orders' }) } },
  ]);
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

const answered = (id: number) => ({
  request: sentOf(entryOf(id, { item: 'a' })),
  bodySaved: true,
  report: reportOf(`report ${id}`, id),
});
const shown = () => useSends.getState().reports.a;

test('puts the last send back in the pane by itself', async () => {
  const engine = fakeEngine({ 'history.open': ({ id }) => answered(id) });
  feed(7);
  render(<LastSend id="a" />);
  await expect.poll(() => shown()?.id).toBe('report 7');
  expect(viewingOf('a')?.isNewest).toBe(true);
  expect(engine.paramsOf('history.open')).toEqual([{ id: 7 }]);
});

test.each([
  ['a newer result', () => showReport('a', reportOf('just sent', 8)), 'just sent'],
  [
    'a send still going',
    () => useSends.setState({ sending: { a: { send: 's', startedAt: 0 } } }),
    undefined,
  ],
])('%s is not covered by the old send read late', async (_, happen, left) => {
  let release = () => {};
  fakeEngine({
    'history.open': ({ id }) => new Promise((done) => (release = () => done(answered(id)))),
  });
  feed(1);
  render(<LastSend id="a" />);
  act(happen);
  await act(async () => release());
  expect(shown()?.id).toBe(left);
});

test('a failed read says why and offers to send again', async () => {
  fakeEngine({
    'history.open': () => {
      throw new Error('the database is locked');
    },
  });
  feed(4);
  render(<LastSend id="a" />);
  expect(await screen.findByText(/database is locked/i)).toBeVisible();
  expect(screen.getByRole('button', { name: 'Send it again' })).toBeEnabled();
});

test('until history is read it does not conclude whether there was a previous send', async () => {
  let answer: (entries: HistoryEntry[]) => void = () => {};
  fakeEngine({ 'history.list': () => new Promise((done) => (answer = done)) });
  const Say = () => String(useHasLast('mới'));
  render(<Say />);
  expect(screen.getByText('null')).toBeVisible();
  await act(async () => answer([]));
  expect(screen.getByText('false')).toBeVisible();
});

test('when history cannot be read the empty pane is not held forever', async () => {
  fakeEngine({
    'history.list': () => {
      throw new Error('cơ sở dữ liệu đang khóa');
    },
  });
  const Say = () => String(useHasLast('hỏng'));
  render(<Say />);
  expect(await screen.findByText('false')).toBeVisible();
});
