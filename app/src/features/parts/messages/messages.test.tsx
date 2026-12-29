import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import type { MessageRow, ReadLog } from '@/engine/api';
import { platform } from '@/platform';
import { ToastHost } from '@/ui/toast';
import { type FakeEngine, fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { MessageList } from './MessageList';

const START = new Date(2026, 0, 2, 9, 30, 0, 5).getTime();

function message(seq: number, more: Partial<MessageRow> = {}): MessageRow {
  return {
    seq,
    at: START + seq * 1204,
    side: seq % 2 ? 'sent' : 'received',
    label: '',
    tags: [],
    kind: 'text',
    preview: `tin số ${seq}`,
    size: 12,
    state: '',
    pair: null,
    ...more,
  };
}

/** A fake message store, also counting positions from the session's first message. */
function store(count: number) {
  const kept = { rows: Array.from({ length: count }, (_, at) => message(at + 1)), dropped: 0 };
  const matching = ({ filter }: ReadLog) =>
    kept.rows.filter(
      (row) =>
        (!filter?.side || row.side === filter.side) &&
        (!filter?.text || row.preview.includes(filter.text)) &&
        (!filter?.labels || filter.labels.includes(row.label)),
    );
  const engine: FakeEngine = fakeEngine({
    'live.page': (params) => {
      const rows = matching(params);
      const base = params.filter && Object.keys(params.filter).length ? 0 : kept.dropped;
      const from = Math.max(params.from, base);
      const end = Math.min(params.from + params.count, base + rows.length);
      return {
        rows: rows.slice(from - base, Math.max(from, end) - base),
        total: base + rows.length,
        base,
        dropped: kept.dropped,
        oldest: kept.rows[0]?.seq ?? null,
      };
    },
    'live.message': ({ seq }) => ({
      kind: 'text',
      text: `toàn bộ tin ${seq}`,
      cut: false,
      size: 12,
      sincePrevious: seq === 1 ? null : 1204,
    }),
  });
  const changed = () =>
    engine.emit({
      type: 'liveChanged',
      log: 'phiên',
      total: kept.dropped + kept.rows.length,
      last: kept.rows.at(-1)?.seq ?? 0,
      dropped: kept.dropped,
    });
  return { kept, engine, changed };
}

const list = () => screen.getByRole('listbox', { name: 'Messages' });
const options = () => within(list()).queryAllByRole('option');
const texts = () => options().map((option) => option.textContent ?? '');
const detail = () => screen.queryByRole('region', { name: 'Message details' });
const option = (preview: string) =>
  options().find((one) => within(one).queryByText(preview)) as HTMLElement;

/** jsdom does not really scroll, so it records the scroll position itself. */
function scrollable() {
  let top = 0;
  Object.defineProperty(list(), 'scrollTop', {
    configurable: true,
    get: () => top,
    set: (next: number) => {
      top = next;
    },
  });
  return (next: number) => {
    top = next;
    fireEvent.scroll(list());
  };
}

beforeEach(() => fillWorld());

it('newest on top, each row with direction, time, label, tag, preview and size', async () => {
  const { kept } = store(1);
  kept.rows.push(
    message(2, { label: 'giá', tags: [['qos', '1']], state: 'chờ xác nhận', size: 2048 }),
  );
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(2));
  const [newest, oldest] = texts();
  for (const part of [
    'Received',
    '09:30:02.413',
    'giá',
    'qos: 1',
    'tin số 2',
    'chờ xác nhận',
    '2 KB',
  ]) {
    expect(newest).toContain(part);
  }
  expect(oldest).toContain('Sent');
  expect(screen.getByRole('status')).toHaveTextContent('2 messages');
});

it('with no messages it says where they will appear, and the first shows by itself', async () => {
  const { kept, changed } = store(0);
  render(<MessageList log="phiên" />);
  expect(await screen.findByText('No messages yet')).toBeVisible();
  kept.rows.push(message(1));
  changed();
  await waitFor(() => expect(texts()[0]).toContain('tin số 1'));
  expect(screen.queryByText('No messages yet')).toBeNull();
});

it('clicking a row opens its content, arrows change message, click again or Esc collapses', async () => {
  store(3);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(3));
  await userEvent.click(option('tin số 2'));
  const shown = () => detail()?.textContent ?? '';
  await waitFor(() => expect(shown()).toContain('toàn bộ tin 2'));
  expect(shown()).toContain('1.204 s after the previous message');
  expect(shown()).toContain('09:30:02.413 AM 1/2/2026');

  list().focus();
  await userEvent.keyboard('{ArrowDown}');
  await waitFor(() => expect(shown()).toContain('toàn bộ tin 1'));
  expect(shown()).not.toContain('after the previous message');
  await userEvent.keyboard('{Home}');
  await waitFor(() => expect(shown()).toContain('toàn bộ tin 3'));
  await userEvent.keyboard('{Escape}');
  expect(detail()).toBeNull();
  await userEvent.keyboard('{Enter}');
  expect(detail()).not.toBeNull();
  await userEvent.click(option('tin số 3'));
  expect(detail()).toBeNull();

  // Esc inside the details pane also collapses it, and keys return to the list.
  await userEvent.click(option('tin số 3'));
  (await screen.findByRole('textbox', { name: 'Message content' })).focus();
  await userEvent.keyboard('{Escape}');
  expect(detail()).toBeNull();
  expect(list()).toHaveFocus();
});

it('Shift-clicking a second message records the time between the two', async () => {
  store(4);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(4));
  const user = userEvent.setup();
  await user.click(option('tin số 1'));
  await user.keyboard('{Shift>}');
  await user.click(option('tin số 4'));
  await user.keyboard('{/Shift}');
  expect(screen.getByText('3.612 s between the two messages')).toBeVisible();
  await user.click(screen.getByRole('button', { name: 'Stop comparing times' }));
  expect(screen.queryByText(/between the two messages/)).toBeNull();
});

it('Shift and arrows compare times by keyboard', async () => {
  store(4);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(4));
  list().focus();
  await userEvent.keyboard('{ArrowDown}{Shift>}{ArrowDown}{ArrowDown}{/Shift}');
  expect(screen.getByText('2.408 s between the two messages')).toBeVisible();
  const chosen = options().filter((one) => one.getAttribute('aria-selected') === 'true');
  expect(chosen).toHaveLength(2);
  // Back at the first message there is nothing to compare with.
  await userEvent.keyboard('{Shift>}{ArrowUp}{ArrowUp}{/Shift}');
  expect(screen.queryByText(/between the two messages/)).toBeNull();
});

it('deleting then immediately getting new messages does not switch the details to another', async () => {
  const { kept, changed } = store(3);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(3));
  await userEvent.click(option('tin số 2'));
  await waitFor(() => expect(detail()?.textContent).toContain('toàn bộ tin 2'));
  kept.rows = [4, 5, 6, 7].map((seq) => message(seq));
  changed();
  await waitFor(() => expect(texts()[0]).toContain('tin số 7'));
  expect(detail()).toBeNull();
});

it('with millions of messages arriving while reading one place the list still draws', async () => {
  const { kept, changed } = store(60);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(texts()[0]).toContain('tin số 60'));
  scrollable()(28 * 40);
  await waitFor(() => expect(option('tin số 20')).toBeDefined());
  kept.dropped = 3_000_000;
  changed();
  await screen.findByText(/Dropped the 3,000,000 oldest/);
  const space = list().firstElementChild as HTMLElement;
  expect(Number.parseInt(space.style.height, 10)).toBeLessThan(30_000_000);
});

it('at the top new messages show by themselves; scrolled down it stays and counts new ones', async () => {
  const { kept, changed } = store(200);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(texts()[0]).toContain('tin số 200'));
  kept.rows.push(message(201));
  changed();
  await waitFor(() => expect(texts()[0]).toContain('tin số 201'));

  const scrollTo = scrollable();
  scrollTo(28 * 100);
  await waitFor(() => expect(option('tin số 101')).toBeDefined());
  kept.rows.push(message(202), message(203));
  changed();
  expect(await screen.findByRole('button', { name: '2 new' })).toBeVisible();
  // Adding two rows above scrolls exactly two rows more.
  expect(list().scrollTop).toBe(28 * 102);
  expect(option('tin số 101')).toBeDefined();

  await userEvent.click(screen.getByRole('button', { name: '2 new' }));
  expect(list().scrollTop).toBe(0);
  fireEvent.scroll(list());
  await waitFor(() => expect(texts()[0]).toContain('tin số 203'));
  expect(screen.queryByRole('button', { name: /new/ })).toBeNull();
});

it('the message being read, once dropped, stays in place and says so', async () => {
  const { kept, changed } = store(60);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(texts()[0]).toContain('tin số 60'));
  const scrollTo = scrollable();
  scrollTo(28 * 50);
  await waitFor(() => expect(option('tin số 10')).toBeDefined());
  await userEvent.click(option('tin số 10'));
  await waitFor(() => expect(detail()?.textContent).toContain('toàn bộ tin 10'));

  kept.rows.splice(0, 20);
  kept.dropped = 20;
  changed();
  await waitFor(() =>
    expect(screen.getByText('Dropped the 20 oldest messages to make room')).toBeVisible(),
  );
  expect(detail()?.textContent).toContain('This message was dropped to make room');
  expect(detail()?.textContent).toContain('toàn bộ tin 10');
  expect(list().scrollTop).toBe(28 * 50);
});

it('filter by text, direction and label, saying so when nothing matches', async () => {
  const { kept, engine } = store(3);
  kept.rows[0] = message(1, { label: 'đăng ký' });
  render(<MessageList log="phiên" labels={['đăng ký']} hidden={['nhịp']} />);
  await waitFor(() => expect(options()).toHaveLength(3));
  await userEvent.type(screen.getByRole('searchbox', { name: 'Search messages' }), 'không có');
  expect(await screen.findByText('No matching messages')).toBeVisible();
  expect(screen.getByRole('status')).toHaveTextContent('0 matching');
  await userEvent.clear(screen.getByRole('searchbox', { name: 'Search messages' }));
  await userEvent.click(screen.getByRole('combobox', { name: 'Direction' }));
  await userEvent.click(await screen.findByRole('option', { name: 'Received' }));
  await waitFor(() => expect(options()).toHaveLength(1));
  expect(engine.paramsOf('live.page').at(-1)?.filter).toEqual({
    side: 'received',
    hiddenLabels: ['nhịp'],
  });
});

it('deleting can be undone, saving writes exactly the filtered messages', async () => {
  const { kept, engine, changed } = store(2);
  const pick = vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/tmp/tin.jsonl');
  render(
    <>
      <MessageList log="phiên" />
      <ToastHost />
    </>,
  );
  await waitFor(() => expect(options()).toHaveLength(2));
  await userEvent.click(screen.getByRole('button', { name: 'More actions for the message list' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Save messages to file…' }));
  await waitFor(() =>
    expect(engine.paramsOf('live.save')).toEqual([
      { log: 'phiên', filter: {}, path: '/tmp/tin.jsonl' },
    ]),
  );
  expect(pick.mock.lastCall?.[0].name).toBe('tin-nhan.jsonl');

  await userEvent.click(screen.getByRole('button', { name: 'Clear all messages' }));
  kept.rows = [];
  changed();
  await waitFor(() => expect(options()).toHaveLength(0));
  await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
  expect(engine.paramsOf('live.restore')).toEqual([{ log: 'phiên' }]);
});

it('the details save exactly one message', async () => {
  const { engine } = store(1);
  vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/tmp/tin-1.txt');
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(1));
  await userEvent.click(option('tin số 1'));
  await userEvent.click(await screen.findByRole('button', { name: 'Save to file…' }));
  await waitFor(() =>
    expect(engine.paramsOf('live.save')).toEqual([
      { log: 'phiên', seq: 1, path: '/tmp/tin-1.txt' },
    ]),
  );
});
