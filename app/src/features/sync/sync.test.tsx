import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type {
  KnownWorkspace,
  LinkState,
  MonitorSummary,
  QuestionView,
  SpotSide,
  TrashItem,
  WorkspaceInfo,
} from '@/engine/api';
import { register } from '@/shell/registry';
import { workspaceMenu } from '@/shell/workspaceActions';
import { blankRequest } from '@/state/blank';
import { recall } from '@/state/memory';
import { useSession } from '@/state/session';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { disconnect } from './actions';
import { openConnect } from './ConnectDialog';
import { sync } from './index';
import { openQuestions } from './QuestionDialog';
import { SyncStatus } from './SyncStatus';
import { SyncView } from './SyncView';
import { useSync } from './state';
import { partKind, statusOf } from './words';

const state = (change: Partial<LinkState> = {}): LinkState => ({
  mode: 'auto',
  phase: 'idle',
  why: null,
  message: null,
  pending: 0,
  questions: 0,
  held: 0,
  syncedAt: null,
  server: { id: 's', name: 'may-nhom', address: 'https://may-nhom' },
  account: 'an',
  removals: [],
  branch: null,
  asking: [],
  git: false,
  ...change,
});

beforeEach(() => useSync.setState({ state: null }));

const noon = new Date().setHours(12, 0, 0, 0);

describe('dòng trạng thái đồng bộ', () => {
  it.each([
    [{ phase: 'offline', pending: 4 }, 'Mất mạng, còn 4 thay đổi chưa gửi'],
    [{ phase: 'working', pending: 4 }, 'Đang gửi 4 thay đổi'],
    [{ phase: 'idle', pending: 2 }, 'Còn 2 thay đổi chưa gửi'],
    [{ phase: 'signedOut', pending: 2 }, 'Đã đăng xuất'],
    [{ phase: 'offline', questions: 2 }, '2 chỗ cần chọn'],
    [{ phase: 'stopped', why: 'gone' }, 'Không còn workspace trên server'],
    [{ phase: 'idle' }, 'Chưa đồng bộ'],
    [{ phase: 'idle', held: 2, syncedAt: noon }, 'Đã đồng bộ 12:00, 2 mục đang chờ'],
  ] as const)('%o', (change, words) => {
    expect(statusOf(state(change)).text).toBe(words);
  });

  it('chưa nối thì thanh dưới không hiện gì', () => {
    fillWorld([]);
    useSync.setState({ state: state({ phase: 'off' }) });
    const { container } = render(<SyncStatus />);
    expect(container).toBeEmptyDOMElement();
  });
});

const invite = 's1post://server?at=https://may-nhom:8443';
const fingerprint = 'ab'.repeat(32);

it('chứng chỉ lạ thì bắt so vân tay rồi mới hỏi mật khẩu, sai mật khẩu thì giữ chữ đã gõ', async () => {
  const engine = fakeEngine({
    'remote.peek': () => ({
      address: 'https://may-nhom:8443/',
      pin: fingerprint,
      unconfirmed: true,
      known: null,
      moved: null,
    }),
    'remote.signIn': () => Promise.reject(new Error('sai tên hoặc mật khẩu')),
  });
  fillWorld([]);
  render(<DialogHost />);
  void openConnect(invite);
  const next = await screen.findByRole('button', { name: 'Tiếp' });
  await userEvent.click(next);
  expect(await screen.findByRole('checkbox', { name: 'Vân tay khớp' })).not.toBeChecked();
  expect(next).toBeDisabled();
  await userEvent.click(screen.getByRole('checkbox', { name: 'Vân tay khớp' }));
  await userEvent.click(next);
  await userEvent.type(await screen.findByRole('textbox', { name: 'Tên đăng nhập' }), 'an');
  await userEvent.type(screen.getByLabelText('Mật khẩu'), 'abc');
  await userEvent.click(screen.getByRole('button', { name: 'Đăng nhập' }));
  expect(await screen.findByRole('alert')).toHaveTextContent('Sai tên hoặc mật khẩu');
  expect(screen.getByRole('textbox', { name: 'Tên đăng nhập' })).toHaveValue('an');
  // Gõ lại là đè lên mật khẩu sai, không phải bấm chuột xóa trước.
  const secret = screen.getByLabelText<HTMLInputElement>('Mật khẩu');
  await waitFor(() => expect(secret).toHaveFocus());
  expect([secret.selectionStart, secret.selectionEnd]).toEqual([0, 3]);
  expect(engine.paramsOf('remote.signIn')).toEqual([
    {
      address: 'https://may-nhom:8443/',
      pin: fingerprint,
      login: 'an',
      password: 'abc',
      stay: true,
    },
  ]);
  // Gõ nhầm địa chỉ thì quay lại được, chữ cũ còn nguyên.
  await userEvent.click(screen.getByRole('button', { name: 'Quay lại' }));
  expect(screen.getByRole('textbox', { name: 'Link mời hoặc địa chỉ' })).toHaveValue(invite);
  await userEvent.click(screen.getByRole('button', { name: 'Hủy' }));
});

const side = (text: string): SpotSide => ({ text, syntax: 'text', off: false, more: [] });

const question = (id: string, name: string): QuestionView => ({
  id,
  item: id,
  kind: 'request',
  name,
  fields: ['url'],
  by: 'Lan',
  currentBy: { who: 'you' },
  otherBy: { who: 'person', name: 'Lan' },
  currentAt: Date.now() - 2 * 60_000,
  at: Date.now() - 3 * 60_000,
  current: 'url: https://toi\n',
  other: 'url: https://lan\n',
  hidden: false,
  spots: [
    {
      key: '/url',
      part: 'url',
      inner: null,
      row: null,
      current: side('https://toi'),
      other: side('https://lan'),
    },
  ],
});

it('nhiều chỗ thì đi qua lại được, chọn xong sang chỗ kế và hoàn tác được', async () => {
  let list = [question('a', 'Đăng nhập'), question('b', '')];
  const engine = fakeEngine({
    'sync.questions': () => list,
    'sync.answer': () => {
      list = list.slice(1);
      return { undo: 'u-1', added: null };
    },
  });
  fillWorld([]);
  useSync.setState({ state: state({ questions: 2 }) });
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  void openQuestions();
  expect(await screen.findByRole('dialog', { name: 'Chọn bản cho “Đăng nhập”' })).toBeVisible();
  expect(screen.getByText('1 trên 2')).toBeVisible();
  // Vừa mở, nút đầu tiên ở đáy hộp đang được chọn: mũi tên phải chạy ngay từ đó.
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Giữ bản đang dùng' })).toHaveFocus(),
  );
  await userEvent.keyboard('{ArrowRight}');
  expect(screen.getByRole('dialog', { name: 'Chọn bản cho “Chưa đặt tên”' })).toBeVisible();
  await userEvent.keyboard('{ArrowLeft}');
  expect(screen.getByText('1 trên 2')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Mục sau' }));
  expect(screen.getByRole('dialog', { name: 'Chọn bản cho “Chưa đặt tên”' })).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Mục trước' }));
  await userEvent.click(screen.getByRole('button', { name: 'Lấy bản kia' }));
  expect(await screen.findByRole('dialog', { name: 'Chọn bản cho “Chưa đặt tên”' })).toBeVisible();
  expect(engine.paramsOf('sync.answer')).toEqual([{ question: 'a', take: 'theirs' }]);
  await userEvent.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
  await waitFor(() => expect(engine.paramsOf('sync.undoAnswer')).toEqual([{ undo: 'u-1' }]));
});

it('danh sách câu hỏi tới trễ thì nút đầu tiên vẫn được chọn', async () => {
  let arrive = (_list: QuestionView[]) => {};
  const late = new Promise<QuestionView[]>((done) => {
    arrive = done;
  });
  fakeEngine({ 'sync.questions': () => late });
  fillWorld([]);
  useSync.setState({ state: state({ questions: 1 }) });
  render(<DialogHost />);
  void openQuestions();
  const dialog = await screen.findByRole('dialog', { name: 'Chỗ cần chọn' });
  await waitFor(() => expect(dialog).toHaveFocus());
  await act(async () => arrive([question('a', 'Đăng nhập')]));
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Giữ bản đang dùng' })).toHaveFocus(),
  );
});

it.each([
  [{ who: 'you' }, { who: 'person', name: 'Lan' }, 'Bản đang dùng · của bạn', 'Bản của Lan'],
  [
    { who: 'person', name: 'Lan' },
    { who: 'had' },
    'Bản đang dùng · của Lan',
    'Bản máy này từng có',
  ],
  [{ who: 'unknown' }, { who: 'unknown' }, 'Bản đang dùng', 'Bản kia'],
] as const)(
  'mỗi cột nói đúng bản đó của ai và từ lúc nào: %o %o',
  async (currentBy, otherBy, left, right) => {
    const asked = { ...question('a', 'Đăng nhập'), currentBy, otherBy };
    fakeEngine({ 'sync.questions': () => [asked] });
    fillWorld([]);
    useSync.setState({ state: state({ questions: 1 }) });
    render(<DialogHost />);
    void openQuestions();
    expect(await screen.findByText(`${left} · 2 phút trước`)).toBeVisible();
    expect(screen.getByText(`${right} · 3 phút trước`)).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Đóng' }));
  },
);

it('ở khu nháp chỉ tải workspace của nhóm về được, không đưa khu nháp lên', async () => {
  fakeEngine({
    'remote.peek': () => ({
      address: 'https://may-nhom/',
      pin: null,
      unconfirmed: false,
      known: null,
      moved: null,
    }),
    'remote.signIn': () => ({
      id: 's',
      name: 'may-nhom',
      address: 'https://may-nhom/',
      pin: null,
      account: { id: 'a', login: 'an', name: 'An' },
      workspaces: [],
    }),
    'remote.workspaces': () => [],
  });
  fillWorld([]);
  useSession.setState({
    workspace: { id: 'nhap', name: 'Khu nháp', scratch: true } as WorkspaceInfo,
  });
  render(<DialogHost />);
  void openConnect(invite);
  await userEvent.click(await screen.findByRole('button', { name: 'Tiếp' }));
  await userEvent.type(screen.getByLabelText('Tên đăng nhập'), 'an');
  await userEvent.type(screen.getByLabelText('Mật khẩu'), 'mat-khau-thu');
  await userEvent.click(screen.getByRole('button', { name: 'Đăng nhập' }));
  expect(await screen.findByRole('button', { name: 'Tải về' })).toBeVisible();
  expect(screen.queryByText('Đưa lên mới')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Hủy' }));
});

it('menu của workspace đang mở có lối nối với server, rồi lối xem đồng bộ khi đã nối', () => {
  fakeEngine({ 'sync.state': () => state() });
  fillWorld([]);
  register(sync);
  useSession.setState({ workspace: { id: 'w', name: 'Kho', scratch: false } as WorkspaceInfo });
  const known = (id: string) =>
    ({
      id,
      name: 'Kho',
      path: '/kho',
      presence: 'here',
      starred: false,
    }) as unknown as KnownWorkspace;
  const labels = (id: string) =>
    workspaceMenu(known(id)).flatMap((entry) =>
      entry && typeof entry === 'object' && 'label' in entry ? [entry.label] : [],
    );
  useSync.setState({ state: state({ phase: 'off' }) });
  expect(labels('w')).toContain('Đồng bộ với server…');
  // Workspace khác thì chưa mở nên chưa nối được.
  expect(labels('khac')).not.toContain('Đồng bộ với server…');
  useSync.setState({ state: state() });
  expect(labels('w')).toContain('Mở mục Đồng bộ');
  expect(labels('w')).not.toContain('Đồng bộ với server…');
});

it('dòng vừa rồi nào làm ngược được thì có nút: lấy lại thứ bị xóa, xem bản trước', async () => {
  const line = (id: number, what: string, item: string, name: string) => ({
    id,
    at: Date.now(),
    what,
    item,
    kind: 'request',
    name,
    by: 'Lan',
  });
  const engine = fakeEngine({
    'sync.state': () => state(),
    'sync.log': () => [line(3, 'removed', 'mat', 'Hai'), line(2, 'updated', 'con', 'Một')],
    'trash.list': () =>
      [
        { id: 'rac-1', item: 'mat', reason: { why: 'remote', by: 'Lan' } },
      ] as unknown as TrashItem[],
    'trash.restore': () => ({ id: 'mat', parent: null, workspace: 'w', left: [] }),
  });
  fillWorld([{ id: 'con', doc: { kind: 'request', ...blankRequest({ name: 'Một' }) } }]);
  useSync.setState({ state: state({ syncedAt: 1 }) });
  render(<SyncView />);
  await userEvent.click(await screen.findByRole('button', { name: 'Lấy lại Hai' }));
  expect(engine.paramsOf('trash.restore')).toEqual([{ id: 'rac-1' }]);
  await userEvent.click(screen.getByRole('button', { name: 'Xem lịch sử thay đổi của Một' }));
  expect(engine.paramsOf('item.read')).toEqual([{ id: 'con' }]);
  expect(recall('sidePanel', null)).toBe('changes');
});

it('monitor và file định nghĩa bị máy khác xóa thì lấy lại đúng cách của chúng, rồi nút đi mất', async () => {
  const line = (id: number, kind: string, item: string, name: string) => ({
    id,
    at: Date.now(),
    what: 'removed',
    item,
    kind,
    name,
    by: 'Lan',
  });
  let aside = ['mon', 'file-1'];
  const engine = fakeEngine({
    'sync.state': () => state(),
    'sync.log': () => [
      line(2, 'monitor', 'mon', 'Nightly'),
      line(1, 'file', 'file-1', 'proto/shop.proto'),
    ],
    'trash.list': () => [],
    'sync.removedBeside': () => aside,
    'monitor.restore': () => {
      aside = ['file-1'];
      return {} as MonitorSummary;
    },
    'sync.restoreFile': () => {
      aside = [];
      return null;
    },
  });
  fillWorld([]);
  useSync.setState({ state: state({ syncedAt: 1 }) });
  render(<SyncView />);
  await userEvent.click(await screen.findByRole('button', { name: 'Lấy lại Nightly' }));
  expect(engine.paramsOf('monitor.restore')).toEqual([{ id: 'mon' }]);
  await waitFor(() =>
    expect(screen.queryByRole('button', { name: 'Lấy lại Nightly' })).not.toBeInTheDocument(),
  );
  await userEvent.click(screen.getByRole('button', { name: 'Lấy lại proto/shop.proto' }));
  expect(engine.paramsOf('sync.restoreFile')).toEqual([{ path: 'proto/shop.proto' }]);
  await waitFor(() =>
    expect(screen.queryByRole('button', { name: /^Lấy lại/ })).not.toBeInTheDocument(),
  );
  // Chúng không nằm trong thùng rác nên không mời mở thùng rác.
  expect(screen.queryByRole('button', { name: /thùng rác/ })).not.toBeInTheDocument();
});

it('hộp mục biến mất gọi đúng tên monitor và file định nghĩa', () => {
  expect(partKind('monitor')).toBe('Monitor');
  expect(partKind('file')).toBe('File');
  expect(partKind('grpc')).not.toBe(partKind('environment'));
});

it('chỗ đụng của monitor và file định nghĩa gọi tên phần cho người đọc, không để lộ khóa', async () => {
  const of = (kind: string, fields: string[]) => ({ ...question('a', 'Nightly'), kind, fields });
  let list = [of('monitor', ['schedule', 'targets'])];
  fakeEngine({ 'sync.questions': () => list });
  fillWorld([]);
  useSync.setState({ state: state({ questions: 1 }) });
  render(<DialogHost />);
  void openQuestions();
  expect(await screen.findByText(/Hai máy cùng sửa: Lịch chạy, Thứ được chạy\./)).toBeVisible();
  // Chỉ request và environment mới giữ thêm một bản được.
  expect(screen.queryByRole('button', { name: 'Giữ cả hai' })).not.toBeInTheDocument();
  list = [of('file', ['text'])];
  useSync.setState({ state: state({ questions: 2 }) });
  expect(await screen.findByText(/Hai máy cùng sửa: Nội dung\./)).toBeVisible();
  list = [of('mock', ['files'])];
  useSync.setState({ state: state({ questions: 3 }) });
  expect(await screen.findByText(/Hai máy cùng sửa: Code và dữ liệu\./)).toBeVisible();
});

it('ghép tay gửi kèm chữ đã bắt đầu từ đó, và câu vừa được máy khác chọn thì không ghép nữa', async () => {
  const shown = { ...question('a', 'Đăng nhập'), current: 'url: ••••\n', hidden: true };
  let list = [shown];
  const engine = fakeEngine({
    'sync.questions': ({ reveal }) =>
      reveal ? list.map((one) => ({ ...one, current: 'url: https://that\n' })) : list,
    'sync.answer': () => ({ undo: 'u-1', added: null }),
  });
  fillWorld([]);
  useSync.setState({ state: state({ questions: 1 }) });
  render(<DialogHost />);
  void openQuestions();
  await userEvent.click(await screen.findByRole('button', { name: 'Ghép tay' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Dùng bản vừa ghép' }));
  const text = 'url: https://that\n';
  await waitFor(() =>
    expect(engine.paramsOf('sync.answer')).toEqual([
      { question: 'a', take: 'merged', from: text, text },
    ]),
  );
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

  void openQuestions();
  await screen.findByRole('button', { name: 'Ghép tay' });
  list = [];
  await userEvent.click(screen.getByRole('button', { name: 'Ghép tay' }));
  expect(await screen.findByText('Không còn chỗ nào cần chọn')).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Dùng bản vừa ghép' })).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Đóng' }));
});

it('nơi xưng là server đã biết mà địa chỉ khác thì nói rõ trước khi gõ mật khẩu', async () => {
  fakeEngine({
    'remote.peek': () => ({
      address: 'https://noi-khac/',
      pin: null,
      unconfirmed: false,
      known: 'may-nhom',
      moved: { from: 'https://may-nhom/', workspaces: ['Kho', 'Đơn hàng'] },
    }),
  });
  fillWorld([]);
  render(<DialogHost />);
  void openConnect('noi-khac');
  await userEvent.click(await screen.findByRole('button', { name: 'Tiếp' }));
  expect(await screen.findByText(/server bạn đã thêm ở https:\/\/may-nhom\//)).toBeVisible();
  expect(screen.getByText(/Kho, Đơn hàng sẽ đồng bộ với nơi này/)).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Hủy' }));
});

it('bỏ nối hỏng thì không báo là đã bỏ nối', async () => {
  fakeEngine({
    'sync.state': () => state(),
    'sync.disconnect': () => Promise.reject(new Error('kho đang bận')),
  });
  fillWorld([]);
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  const done = disconnect();
  await userEvent.click(await screen.findByRole('button', { name: 'Bỏ nối' }));
  await done;
  expect((await screen.findAllByText('Kho đang bận')).length).toBeGreaterThan(0);
  expect(screen.queryByText('Đã bỏ nối')).toBeNull();
});

it('không đọc được trạng thái thì mục Đồng bộ nói vì sao và cho thử lại', async () => {
  let isBroken = true;
  fakeEngine({
    'sync.state': () =>
      isBroken ? Promise.reject(new Error('kho đang bận')) : state({ phase: 'off' }),
  });
  fillWorld([]);
  render(<SyncView />);
  expect(await screen.findByText('Kho đang bận')).toBeVisible();
  isBroken = false;
  await userEvent.click(screen.getByRole('button', { name: 'Thử lại' }));
  expect(await screen.findByText('Chưa nối với server nào')).toBeVisible();
  expect(screen.queryByText('Kho đang bận')).toBeNull();
});

it('thanh dưới đang nói mục biến mất thì bấm vào mở mục Đồng bộ, không mở hộp chọn', async () => {
  fakeEngine({ 'sync.questions': () => [question('a', 'Một')] });
  fillWorld([]);
  const removals = [{ id: 'x', kind: 'request', name: 'Hai' }];
  useSync.setState({
    state: state({ phase: 'stopped', why: 'removals', removals, questions: 1 }),
  });
  render(<SyncStatus />);
  render(<DialogHost />);
  await userEvent.click(screen.getByRole('button', { name: '1 mục biến mất' }));
  expect(recall('sidebar', null)).toBe('sync');
  expect(screen.queryByRole('dialog')).toBeNull();
});
