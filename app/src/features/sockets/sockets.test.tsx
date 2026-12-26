import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it } from 'vitest';
import type { Doc, SendReport, SocketView, WebSocketDoc } from '@/engine/api';
import { contributions, editorFor, register, runCommand } from '@/shell/registry';
import { docOf, editDoc, newRequest, useDocs } from '@/state/docs';
import { showSection } from '@/state/sections';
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
  showSection('websocket', 'chat', 'message');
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
    response: { status: 403, reason: 'Forbidden' },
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
  // Nút sửa phải mở đúng mục của khung soạn.
  await click('Mở Xác thực');
  expect(screen.getByRole('tab', { name: 'Xác thực' })).toHaveAttribute('aria-selected', 'true');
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

it('tên gợi ý cho tin đã lưu không cắt đôi emoji', async () => {
  engine();
  const text = `${'a'.repeat(39)}😀 còn nữa`;
  open(socket({ message: { type: 'text', text } }));
  await click('Lưu tin');
  await userEvent.keyboard('{Enter}');
  expect(current().messages[0]?.name).toBe(`${'a'.repeat(39)}😀…`);
});

it('đóng tab thì ngắt và bỏ luôn phiên', async () => {
  const fake = engine();
  open();
  tabs('chat');
  await click('Nối');
  await screen.findByText('Đã nối');
  act(() => tabs());
  expect(fake.paramsOf('socket.disconnect')).toEqual([{ session: fake.session(), forget: true }]);
});

it('xếp lại tin đã lưu bằng phím, và gửi ngay từ danh sách mà không đụng khung soạn', async () => {
  const fake = engine();
  const saved = (id: string) => ({ id, name: id, type: 'text' as const, text: `tin ${id}` });
  open(socket({ messages: [saved('một'), saved('hai')] }));
  screen.getByRole('button', { name: /^một/ }).focus();
  await userEvent.keyboard('{Alt>}{ArrowDown}{/Alt}');
  expect(current().messages.map(({ id }) => id)).toEqual(['hai', 'một']);
  await click('Gửi tin một');
  await waitFor(() => expect(fake.paramsOf('socket.send')).toHaveLength(1));
  expect(fake.paramsOf('socket.send')[0]).toMatchObject({ message: { text: 'tin một' } });
  expect(current().message.text).toBe('');
});

it('tin quá lớn làm đứt kết nối thì có nút tới đúng ô cỡ tin lớn nhất', async () => {
  const closed = { by: 'tooBig' as const, code: 1009, reason: 'tin 80 MB lớn hơn mức 64 MB' };
  engine({ state: 'closed', closed });
  // Trong app thật, khung đang làm việc mang dấu này.
  document.body.setAttribute('data-tabset-active', '');
  open();
  await click('Nối');
  await click('Tăng cỡ tin lớn nhất');
  await waitFor(() =>
    expect(screen.getByLabelText('Cỡ tin lớn nhất', { selector: 'input' })).toHaveFocus(),
  );
  document.body.removeAttribute('data-tabset-active');
});

it('lệnh lưu tin đang ở mục khác thì quay về mục Tin và mở ô đặt tên', async () => {
  engine();
  open(socket({ message: { type: 'text', text: 'xin giá' } }));
  tabs('chat');
  useTabs.setState({ active: { type: 'item', id: 'chat' } });
  await userEvent.click(screen.getByRole('tab', { name: 'Params' }));
  act(() => runCommand('socket.saveMessage'));
  expect(screen.getByRole('textbox', { name: /Tên mới/ })).toHaveValue('xin giá');
});

it('lệnh Tạo WebSocket mở một nháp trống', () => {
  engine();
  fillWorld([]);
  runCommand('socket.new');
  const made = Object.values(useDocs.getState().docs).map(({ doc }) => doc.kind);
  expect(made).toEqual(['websocket']);
});

it('gửi request HTTP tới ws:// bị từ chối thì chỗ báo lỗi cho đổi loại', () => {
  engine();
  fillWorld([]);
  const id = newRequest({ url: '{{host}}' });
  editDoc<'request'>(id, { url: 'ws://a.test' });
  const error = { code: 'ERR_INVALID_PROTOCOL' } as SendReport['error'];
  const fixes = contributions('sendFixes').flatMap(({ steps }) =>
    steps(id, { error } as SendReport),
  );
  expect(fixes.map(({ label }) => label)).toEqual(['Đổi thành WebSocket']);
  act(() => fixes[0]?.run());
  expect(docOf(id)?.doc).toMatchObject({ kind: 'websocket', url: 'ws://a.test' });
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