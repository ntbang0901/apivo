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

/** Kho tin giả, cũng đếm vị trí từ tin đầu tiên của phiên. */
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

const list = () => screen.getByRole('listbox', { name: 'Các tin' });
const options = () => within(list()).queryAllByRole('option');
const texts = () => options().map((option) => option.textContent ?? '');
const detail = () => screen.queryByRole('region', { name: 'Chi tiết tin' });
const option = (preview: string) =>
  options().find((one) => within(one).queryByText(preview)) as HTMLElement;

/** jsdom không cuộn thật, nên tự ghi vị trí cuộn. */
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

it('mới nhất ở trên, mỗi dòng có chiều, giờ, nhãn, thẻ, đoạn đầu và cỡ', async () => {
  const { kept } = store(1);
  kept.rows.push(
    message(2, { label: 'giá', tags: [['qos', '1']], state: 'chờ xác nhận', size: 2048 }),
  );
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(2));
  const [newest, oldest] = texts();
  for (const part of [
    'Tin nhận',
    '09:30:02,413',
    'giá',
    'qos: 1',
    'tin số 2',
    'chờ xác nhận',
    '2 KB',
  ]) {
    expect(newest).toContain(part);
  }
  expect(oldest).toContain('Tin gửi');
  expect(screen.getByRole('status')).toHaveTextContent('2 tin');
});

it('chưa có tin thì nói tin sẽ hiện ở đâu, tin đầu tiên tự hiện', async () => {
  const { kept, changed } = store(0);
  render(<MessageList log="phiên" />);
  expect(await screen.findByText('Chưa có tin nào')).toBeVisible();
  kept.rows.push(message(1));
  changed();
  await waitFor(() => expect(texts()[0]).toContain('tin số 1'));
  expect(screen.queryByText('Chưa có tin nào')).toBeNull();
});

it('bấm một dòng mở nội dung, mũi tên đổi tin, bấm lại hoặc Esc thì gập', async () => {
  store(3);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(3));
  await userEvent.click(option('tin số 2'));
  const shown = () => detail()?.textContent ?? '';
  await waitFor(() => expect(shown()).toContain('toàn bộ tin 2'));
  expect(shown()).toContain('Sau tin trước 1,204 giây');
  expect(shown()).toContain('09:30:02,413 2/1/2026');

  list().focus();
  await userEvent.keyboard('{ArrowDown}');
  await waitFor(() => expect(shown()).toContain('toàn bộ tin 1'));
  expect(shown()).not.toContain('Sau tin trước');
  await userEvent.keyboard('{Home}');
  await waitFor(() => expect(shown()).toContain('toàn bộ tin 3'));
  await userEvent.keyboard('{Escape}');
  expect(detail()).toBeNull();
  await userEvent.keyboard('{Enter}');
  expect(detail()).not.toBeNull();
  await userEvent.click(option('tin số 3'));
  expect(detail()).toBeNull();

  // Esc khi đang ở trong khung chi tiết cũng gập, rồi phím lại về danh sách.
  await userEvent.click(option('tin số 3'));
  (await screen.findByRole('textbox', { name: 'Nội dung tin' })).focus();
  await userEvent.keyboard('{Escape}');
  expect(detail()).toBeNull();
  expect(list()).toHaveFocus();
});

it('giữ Shift bấm tin thứ hai thì ghi hai tin cách nhau bao lâu', async () => {
  store(4);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(4));
  const user = userEvent.setup();
  await user.click(option('tin số 1'));
  await user.keyboard('{Shift>}');
  await user.click(option('tin số 4'));
  await user.keyboard('{/Shift}');
  expect(screen.getByText('Hai tin cách nhau 3,612 giây')).toBeVisible();
  await user.click(screen.getByRole('button', { name: 'Thôi so giờ' }));
  expect(screen.queryByText(/Hai tin cách nhau/)).toBeNull();
});

it('giữ Shift và mũi tên thì so giờ được bằng phím', async () => {
  store(4);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(4));
  list().focus();
  await userEvent.keyboard('{ArrowDown}{Shift>}{ArrowDown}{ArrowDown}{/Shift}');
  expect(screen.getByText('Hai tin cách nhau 2,408 giây')).toBeVisible();
  const chosen = options().filter((one) => one.getAttribute('aria-selected') === 'true');
  expect(chosen).toHaveLength(2);
  // Về lại tin đầu thì không còn gì để so.
  await userEvent.keyboard('{Shift>}{ArrowUp}{ArrowUp}{/Shift}');
  expect(screen.queryByText(/Hai tin cách nhau/)).toBeNull();
});

it('xóa rồi có tin mới ngay thì khung chi tiết không đổi sang tin khác', async () => {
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

it('đọc một chỗ mà hàng triệu tin về tiếp thì danh sách vẫn vẽ được', async () => {
  const { kept, changed } = store(60);
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(texts()[0]).toContain('tin số 60'));
  scrollable()(28 * 40);
  await waitFor(() => expect(option('tin số 20')).toBeDefined());
  kept.dropped = 3_000_000;
  changed();
  await screen.findByText(/Đã bỏ 3.000.000 tin/);
  const space = list().firstElementChild as HTMLElement;
  expect(Number.parseInt(space.style.height, 10)).toBeLessThan(30_000_000);
});

it('đang ở trên cùng thì tin mới tự hiện, đã cuộn xuống thì đứng yên và báo số tin mới', async () => {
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
  expect(await screen.findByRole('button', { name: '2 tin mới' })).toBeVisible();
  // Thêm hai dòng phía trên thì cuộn thêm đúng hai dòng.
  expect(list().scrollTop).toBe(28 * 102);
  expect(option('tin số 101')).toBeDefined();

  await userEvent.click(screen.getByRole('button', { name: '2 tin mới' }));
  expect(list().scrollTop).toBe(0);
  fireEvent.scroll(list());
  await waitFor(() => expect(texts()[0]).toContain('tin số 203'));
  expect(screen.queryByRole('button', { name: /tin mới/ })).toBeNull();
});

it('tin đang đọc bị bỏ thì vẫn đứng yên và nói đã bỏ', async () => {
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
  await waitFor(() => expect(screen.getByText('Đã bỏ 20 tin cũ nhất để nhường chỗ')).toBeVisible());
  expect(detail()?.textContent).toContain('Tin này đã bị bỏ để nhường chỗ');
  expect(detail()?.textContent).toContain('toàn bộ tin 10');
  expect(list().scrollTop).toBe(28 * 50);
});

it('lọc theo chữ, chiều và nhãn, không thấy gì thì nói rõ', async () => {
  const { kept, engine } = store(3);
  kept.rows[0] = message(1, { label: 'đăng ký' });
  render(<MessageList log="phiên" labels={['đăng ký']} hidden={['nhịp']} />);
  await waitFor(() => expect(options()).toHaveLength(3));
  await userEvent.type(screen.getByRole('searchbox', { name: 'Tìm trong tin' }), 'không có');
  expect(await screen.findByText('Không có tin nào khớp')).toBeVisible();
  expect(screen.getByRole('status')).toHaveTextContent('0 tin khớp');
  await userEvent.clear(screen.getByRole('searchbox', { name: 'Tìm trong tin' }));
  await userEvent.click(screen.getByRole('combobox', { name: 'Chiều của tin' }));
  await userEvent.click(await screen.findByRole('option', { name: 'Tin nhận' }));
  await waitFor(() => expect(options()).toHaveLength(1));
  expect(engine.paramsOf('live.page').at(-1)?.filter).toEqual({
    side: 'received',
    hiddenLabels: ['nhịp'],
  });
});

it('xóa thì hoàn tác được, lưu thì ghi đúng các tin đang lọc', async () => {
  const { kept, engine, changed } = store(2);
  const pick = vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/tmp/tin.jsonl');
  render(
    <>
      <MessageList log="phiên" />
      <ToastHost />
    </>,
  );
  await waitFor(() => expect(options()).toHaveLength(2));
  await userEvent.click(screen.getByRole('button', { name: 'Việc khác với danh sách tin' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Lưu các tin ra file…' }));
  await waitFor(() =>
    expect(engine.paramsOf('live.save')).toEqual([
      { log: 'phiên', filter: {}, path: '/tmp/tin.jsonl' },
    ]),
  );
  expect(pick.mock.lastCall?.[0].name).toBe('tin-nhan.jsonl');

  await userEvent.click(screen.getByRole('button', { name: 'Xóa mọi tin' }));
  kept.rows = [];
  changed();
  await waitFor(() => expect(options()).toHaveLength(0));
  await userEvent.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
  expect(engine.paramsOf('live.restore')).toEqual([{ log: 'phiên' }]);
});

it('chi tiết lưu đúng một tin', async () => {
  const { engine } = store(1);
  vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/tmp/tin-1.txt');
  render(<MessageList log="phiên" />);
  await waitFor(() => expect(options()).toHaveLength(1));
  await userEvent.click(option('tin số 1'));
  await userEvent.click(await screen.findByRole('button', { name: 'Lưu ra file…' }));
  await waitFor(() =>
    expect(engine.paramsOf('live.save')).toEqual([
      { log: 'phiên', seq: 1, path: '/tmp/tin-1.txt' },
    ]),
  );
});
