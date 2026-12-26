import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it } from 'vitest';
import type { Doc, SocketView, WebSocketDoc } from '@/engine/api';
import { editorFor, register, runCommand } from '@/shell/registry';
import { docOf, editDoc, newRequest, useDocs } from '@/state/docs';
import { useTabs } from '@/state/tabs';
import { ToastHost } from '@/ui/toast';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { FEATURES } from '..';
import { blankSocket } from './doc';
import { useSockets } from './live';
import { SocketEditor } from './SocketEditor';

register(...FEATURES);

const socket = (change: Partial<WebSocketDoc> = {}): Doc => ({
  ...blankSocket(),
  url: 'wss://a.test/chat',
  ...change,
});

const view = (session: string, change: Partial<SocketView> = {}): SocketView => ({
  session,
  doc: socket() as SocketView['doc'],
  state: 'open',
  protocol: null,
  since: Date.now(),
  url: 'wss://a.test/chat',
  report: null,
  retry: null,
  closed: null,
  heartbeat: { pings: 0, last: null },
  ...change,
});

/** Phần ruột giả: phiên mở ra ở trạng thái do test chọn. */
function engine(change: Partial<SocketView> = {}, more: Parameters<typeof fakeEngine>[0] = {}) {
  let session = '';
  const fake: FakeEngine = fakeEngine({
    'variables.visible': () => [],
    'variables.dynamic': () => [],
    'item.lineage': () => [],
    'live.page': () => ({ rows: [], total: 0, base: 0, dropped: 0, oldest: null }),
    'socket.connect': (params) => {
      session = params.session;
      return view(session, { doc: params.doc as SocketView['doc'], ...change });
    },
    'socket.send': () => ({ seq: 1, missing: [], barred: null }),
    'socket.sessions': () => (session ? [view(session, change)] : []),
    ...more,
  });
  return { ...fake, session: () => session };
}

function open(doc: Doc = socket()) {
  fillWorld([{ id: 'chat', doc, open: true }]);
  render(
    <>
      <SocketEditor id="chat" />
      <ToastHost />
    </>,
  );
}

const current = () => docOf('chat')?.doc as Doc & WebSocketDoc;
const click = (name: string) => userEvent.click(screen.getByRole('button', { name }));

beforeEach(() => {
  document.documentElement.lang = 'vi';
  sessionStorage.clear();
  useSockets.setState({ workspace: null, tabs: {} });
});

it('bấm Nối thì mở phiên theo những gì đang soạn, rồi bấm Ngắt thì đóng', async () => {
  const fake = engine({ protocol: 'chat.v2' });
  open();
  await click('Nối');
  expect(await screen.findByText('Đã nối')).toBeInTheDocument();
  expect(screen.getByText('Subprotocol: chat.v2')).toBeInTheDocument();
  expect(fake.paramsOf('socket.connect')).toMatchObject([
    { doc: { kind: 'websocket', url: 'wss://a.test/chat' } },
  ]);
  await click('Ngắt');
  expect(fake.paramsOf('socket.disconnect')).toEqual([{ session: fake.session() }]);
});

it('chưa nối mà bấm gửi thì nối trước rồi gửi đúng tin đang soạn', async () => {
  const fake = engine();
  open(socket({ message: { type: 'json', text: '{"chào": 1}' } }));
  await click('Nối rồi gửi');
  await waitFor(() => expect(fake.paramsOf('socket.send')).toHaveLength(1));
  expect(fake.paramsOf('socket.send')[0]).toMatchObject({
    session: fake.session(),
    message: { type: 'json', text: '{"chào": 1}' },
  });
  expect(screen.getByRole('button', { name: 'Gửi' })).toBeInTheDocument();
});

it('server từ chối thì mở thẳng phần Bắt tay có lời server', async () => {
  const report = {
    state: 'failed',
    response: null,
    hops: [],
    error: {
      kind: 'protocol',
      message: 'server trả 403 thay vì mở WebSocket',
      code: null,
      hint: null,
      barred: null,
    },
    warnings: [],
    missingVariables: [],
    barred: [],
    elapsed: 12,
  } as unknown as SocketView['report'];
  engine({ state: 'closed', report, since: null });
  open();
  await click('Nối');
  const tab = await screen.findByRole('tab', { name: 'Bắt tay' });
  await waitFor(() => expect(tab).toHaveAttribute('aria-selected', 'true'));
  expect(screen.getByText(/Server trả 403 thay vì mở WebSocket/)).toBeInTheDocument();
});

it('đang đợi nối lại thì nói còn bao lâu, và cho nối ngay hay thôi', async () => {
  const fake = engine();
  open();
  await click('Nối');
  await screen.findByText('Đã nối');
  const session = fake.session();
  act(() => {
    fake.emit({
      type: 'socketChanged',
      session,
      state: 'waiting',
      retry: { attempt: 2, of: 5, at: Date.now() + 3000 },
      closed: null,
      heartbeat: { pings: 0, last: null },
    });
  });
  expect(screen.getByText('Nối lại sau 3 giây, lần 2 trong 5')).toBeInTheDocument();
  await click('Nối ngay');
  expect(fake.paramsOf('socket.retry')).toEqual([{ session }]);
  const waiting = screen.getByRole('button', { name: 'Nối ngay' }).parentElement as HTMLElement;
  await userEvent.click(within(waiting).getByRole('button', { name: 'Thôi' }));
  expect(fake.paramsOf('socket.disconnect')).toEqual([{ session }]);
});

it('sửa header lúc đang nối thì nhắc phải nối lại mới áp dụng', async () => {
  engine();
  open();
  await click('Nối');
  await screen.findByText('Đã nối');
  const note = /Ngắt và nối lại để áp dụng/;
  expect(screen.queryByText(note)).not.toBeInTheDocument();
  act(() => editDoc<'websocket'>('chat', { message: { type: 'text', text: 'khác' } }));
  expect(screen.queryByText(note)).not.toBeInTheDocument();
  act(() =>
    editDoc<'websocket'>('chat', {
      headers: [{ name: 'X-A', value: '1', description: '', enabled: true }],
    }),
  );
  expect(screen.getByText(note)).toBeInTheDocument();
});

it('lưu tin đang soạn, nạp lại, xóa rồi hoàn tác', async () => {
  engine();
  open(socket({ message: { type: 'text', text: 'xin chào\ndòng hai' } }));
  await click('Lưu tin');
  await userEvent.keyboard('{Enter}');
  expect(current().messages).toMatchObject([{ name: 'xin chào', text: 'xin chào\ndòng hai' }]);
  act(() => editDoc<'websocket'>('chat', { message: { type: 'text', text: '' } }));
  const saved = screen.getByRole('button', { name: /^xin chào/ });
  await userEvent.click(saved);
  expect(current().message.text).toBe('xin chào\ndòng hai');
  saved.focus();
  await userEvent.keyboard('{Delete}');
  expect(current().messages).toEqual([]);
  await click('Hoàn tác');
  expect(current().messages).toHaveLength(1);
});

it('két giữ tin lại thì nói máy nào, và cho phép xong là gửi lại đúng tin đó', async () => {
  let isAllowed = false;
  const fake = engine(
    {},
    {
      'socket.send': () =>
        isAllowed
          ? { seq: 1, missing: [], barred: null }
          : { seq: null, missing: [], barred: { name: 'khóa', host: 'a.test', redirected: false } },
      'vault.allow': () => {
        isAllowed = true;
        return null;
      },
    },
  );
  open(socket({ message: { type: 'text', text: '{{vault:khóa}}' } }));
  await click('Nối rồi gửi');
  expect(
    await screen.findByText(/Giá trị khóa trong két không được phép tới a\.test/),
  ).toBeVisible();
  await click('Cho phép máy này rồi gửi');
  await waitFor(() => expect(fake.paramsOf('socket.send')).toHaveLength(2));
  expect(screen.queryByText(/không được phép tới/)).not.toBeInTheDocument();
});

const tabs = (...ids: string[]) => {
  const list = ids.map((id) => ({
    type: 'tab' as const,
    id,
    data: { type: 'item' as const, id },
  }));
  const { model } = useTabs.getState();
  useTabs.setState({
    model: { ...model, root: { type: 'tabset', id: 'main', tabs: list } } as typeof model,
  });
};

it('đóng tab thì ngắt và bỏ luôn phiên', async () => {
  const fake = engine();
  open();
  tabs('chat');
  await click('Nối');
  await screen.findByText('Đã nối');
  act(() => tabs());
  expect(fake.paramsOf('socket.disconnect')).toEqual([{ session: fake.session(), forget: true }]);
});

it('lệnh Tạo WebSocket mở một nháp trống', () => {
  engine();
  fillWorld([]);
  runCommand('socket.new');
  const made = Object.values(useDocs.getState().docs).map(({ doc }) => doc.kind);
  expect(made).toEqual(['websocket']);
});

it('request HTTP mang địa chỉ ws:// thì gợi ý đổi sang WebSocket', async () => {
  engine();
  fillWorld([]);
  const id = newRequest({ url: 'ws://a.test/chat' });
  function Active() {
    const Editor = useDocs(({ docs }) => editorFor(docs[id]?.doc.kind ?? 'request'));
    return Editor ? <Editor id={id} /> : null;
  }
  render(<Active />);
  expect(screen.getByText('Đây là địa chỉ WebSocket')).toBeInTheDocument();
  await click('Đổi thành WebSocket');
  expect(docOf(id)?.doc).toMatchObject({ kind: 'websocket', url: 'ws://a.test/chat' });
});
