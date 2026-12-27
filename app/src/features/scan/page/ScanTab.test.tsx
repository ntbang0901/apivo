import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { ScanPlace, ScanReport, ScanValue } from '@/engine/api';
import { useSession } from '@/state/session';
import { useTabs } from '@/state/tabs';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { scan } from '..';
import { ScanTab } from './ScanTab';
import { useScanPage } from './state';

const value = (change: Partial<ScanValue>): ScanValue => ({
  key: 'a',
  status: 'new',
  reason: '',
  rule: 'github-pat',
  label: 'GitHub token',
  confidence: 'high',
  masked: 'ghp_••••••2X',
  committed: false,
  manage: 'https://github.com/settings/tokens',
  firstSeen: 1,
  lastSeen: 2,
  places: 2,
  workspaces: ['w', 'k'],
  example: { name: 'Request r', pointer: '/headers/0/value', field: 'Authorization' },
  ...change,
});

const workspaces = (at: number | null) => [
  { id: 'w', root: '/w', name: 'Kho một', scratch: false, at, items: 3, places: 1 },
  { id: 'k', root: '/k', name: 'Kho hai', scratch: false, at, items: 2, places: 1 },
];

const place = (workspace: string, item: string): ScanPlace => ({
  workspace,
  root: `/${workspace}`,
  workspaceName: workspace === 'w' ? 'Kho một' : 'Kho hai',
  item,
  name: `Request ${item}`,
  pointer: '/headers/0/value',
  from: 6,
  to: 46,
  field: 'Authorization',
  ignored: false,
});

beforeEach(() => {
  useScanPage.setState({
    report: null,
    problem: null,
    job: null,
    failed: [],
    places: {},
    isKeeping: false,
  });
  useSession.setState({ workspace: null });
});

function open(report: { now: ScanReport }, more: Parameters<typeof fakeEngine>[0] = {}) {
  const engine = fakeEngine({
    'scan.list': () => report.now,
    'scan.places': () => [place('w', 'r'), place('k', 's')],
    'scan.run': () => ({ workspaces: 2, items: 5, places: 2, failed: ['/x: mất'], stopped: false }),
    'scan.mark': () => null,
    'scan.patterns': () => [],
    'scan.kinds': () => ['AWS access key ID', 'GitHub token'],
    'scan.history': () => ({ workspaces: 2, found: 1, failed: [], stopped: false }),
    'scan.move': () => ({
      moved: [{ name: 'github_pat', places: 1 }],
      items: [],
      left: [],
      undo: '1',
    }),
    'scan.undo': () => ({ items: [], changed: [] }),
    ...more,
  });
  fillWorld([]);
  useSession.setState({ workspace: { id: 'w', path: '/w', name: 'Kho một' } as never });
  act(() => useTabs.setState({ active: { type: 'scan', id: 'scan' } }));
  render(
    <>
      <ScanTab />
      <DialogHost />
      <ToastHost />
    </>,
  );
  return engine;
}

const button = (name: string | RegExp) => screen.getByRole('button', { name });

test('chưa quét thì mời quét, quét xong nói đã xem bao nhiêu và chỗ không mở được', async () => {
  expect(scan.tabs?.[0]?.type).toBe('scan');
  const report = { now: { values: [], workspaces: workspaces(null) } as ScanReport };
  const engine = open(report);
  expect(await screen.findByText('Chưa quét lần nào')).toBeInTheDocument();
  report.now = { values: [], workspaces: workspaces(Date.now()) };
  await userEvent.click(button('Quét mọi workspace'));
  expect(await screen.findByText('Không thấy bí mật nào viết thẳng')).toBeInTheDocument();
  expect(screen.getByText(/5 phần tử trong 2 workspace/)).toBeInTheDocument();
  expect(screen.getByText('/x: mất')).toBeInTheDocument();
  expect(engine.paramsOf('scan.run')).toHaveLength(1);
});

test('gom theo giá trị, mở ra thấy chỗ, cất vào biến ở từng workspace', async () => {
  const engine = open({ now: { values: [value({})], workspaces: workspaces(1) } });
  const list = await screen.findByRole('list', { name: 'Bí mật bị lộ' });
  expect(
    within(list).getByText('2 chỗ · Kho một, Kho hai · Header Authorization trong “Request r”'),
  ).toBeInTheDocument();
  expect(within(list).getByText('Khả năng cao')).toBeInTheDocument();
  await userEvent.click(button(/^GitHub token/));
  expect(await screen.findByText('Request s')).toBeInTheDocument();
  expect(screen.getByText(/^Thấy lần đầu .+, lần cuối .+\.$/)).toBeInTheDocument();
  await userEvent.click(button('Cất vào biến bí mật'));
  expect(await screen.findByText('Đã cất vào github_pat, thay 2 chỗ')).toBeInTheDocument();
  const spot = (item: string) => [{ item, pointer: '/headers/0/value', from: 6 }];
  expect(engine.paramsOf('scan.move')).toEqual([
    { drafts: [], places: spot('r'), target: { kind: 'variable' } },
    { root: '/k', drafts: [], places: spot('s'), target: { kind: 'variable' } },
  ]);
  await userEvent.click(button('Hoàn tác'));
  expect(engine.paramsOf('scan.undo')).toEqual([
    { root: '/k', token: '1', drafts: [] },
    { token: '1', drafts: [] },
  ]);
});

test('giá trị đã commit nói phải thu hồi, chọn nhiều dòng thì đánh dấu một lượt', async () => {
  const values = [
    value({ status: 'stored', committed: true, places: 0, workspaces: [] }),
    value({ key: 'b', masked: 'sk_••••••99', confidence: 'certain' }),
    value({ key: 'c', masked: 'xx_••••••11', status: 'revoked' }),
  ];
  const engine = open({ now: { values, workspaces: workspaces(1) } });
  expect(await screen.findByText(/phải thu hồi khóa hoặc đổi mật khẩu/)).toBeInTheDocument();
  expect(screen.getByText('Đã cất, chưa thu hồi')).toBeInTheDocument();
  expect(screen.queryByText('xx_••••••11')).not.toBeInTheDocument();
  expect(screen.getByRole('radio', { name: 'Cần xử lý (2)' })).toBeChecked();
  await userEvent.click(screen.getByRole('checkbox', { name: 'Chọn tất cả' }));
  expect(screen.getByText('Đang chọn 2')).toBeInTheDocument();
  await userEvent.click(button('Đánh dấu…'));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Đã thu hồi khóa' }));
  expect(engine.paramsOf('scan.mark')).toEqual([
    { keys: ['b', 'a'], status: 'revoked', reason: '' },
  ]);
});

test('tìm trong lịch sử Git thì nói thấy bao nhiêu giá trị từng được commit', async () => {
  const report = { now: { values: [], workspaces: workspaces(1) } as ScanReport };
  const engine = open(report);
  await userEvent.click(await screen.findByRole('button', { name: 'Tìm trong lịch sử Git' }));
  report.now = { values: [value({ committed: true, places: 0 })], workspaces: workspaces(1) };
  expect(await screen.findByText('Thấy 1 giá trị từng được commit')).toBeInTheDocument();
  expect(engine.paramsOf('scan.history')).toHaveLength(1);
});

test('hộp mẫu riêng cho xem app đã nhận sẵn những loại nào', async () => {
  open({ now: { values: [], workspaces: workspaces(1) } });
  await userEvent.click(await screen.findByRole('button', { name: 'Mẫu riêng…' }));
  await userEvent.click(await screen.findByText('App đã nhận sẵn 2 loại khóa'));
  expect(screen.getByText('AWS access key ID')).toBeVisible();
  await userEvent.keyboard('{Escape}');
});

test('giá trị chỉ còn trong lịch sử vẫn bỏ qua được, chấp nhận rồi thì thôi là việc phải làm', async () => {
  const values = [
    value({ committed: true, places: 0, workspaces: [], example: null }),
    value({ key: 'b', masked: 'sk_••••••99', committed: true, status: 'accepted' }),
  ];
  const engine = open({ now: { values, workspaces: workspaces(1) } });
  expect(await screen.findByRole('radio', { name: 'Cần xử lý (1)' })).toBeChecked();
  await userEvent.click(button('Cách xử lý'));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Không phải bí mật…' }));
  expect(await screen.findByText(/chỉ máy này nhớ/)).toBeInTheDocument();
  await userEvent.click(button('Bỏ qua giá trị này'));
  expect(engine.paramsOf('scan.mark')).toEqual([{ keys: ['a'], status: 'ignored', reason: '' }]);
});

test('file đã đổi từ lần quét trước thì quét lại đúng workspace đó', async () => {
  const engine = open(
    { now: { values: [value({})], workspaces: workspaces(1) } },
    {
      'scan.move': () => {
        throw new Error('chỗ này đã đổi');
      },
    },
  );
  await userEvent.click(await screen.findByRole('button', { name: 'Cất vào biến bí mật' }));
  // Vừa hiện ở góc màn hình, vừa đọc cho trình đọc màn hình.
  expect(await screen.findAllByText(/Kho hai: Chỗ này đã đổi/)).not.toHaveLength(0);
  expect(engine.paramsOf('scan.run').map(({ roots }) => roots)).toEqual([['/w', '/k']]);
});

test('đang cất thì bấm thêm không cất lần nữa', async () => {
  let finish = () => {};
  const engine = open(
    { now: { values: [value({ workspaces: ['w'] })], workspaces: workspaces(1) } },
    {
      'scan.places': () => [place('w', 'r')],
      'scan.move': () =>
        new Promise((resolve) => {
          finish = () =>
            resolve({ moved: [{ name: 'khoa', places: 1 }], items: [], left: [], undo: '1' });
        }),
    },
  );
  const keep = await screen.findByRole('button', { name: 'Cất vào biến bí mật' });
  await userEvent.dblClick(keep);
  expect(keep).toBeDisabled();
  act(() => finish());
  expect(await screen.findAllByText('Đã cất vào khoa, thay 1 chỗ')).not.toHaveLength(0);
  expect(engine.paramsOf('scan.move')).toHaveLength(1);
});

test('khu nháp mang tên theo ngôn ngữ đang chọn, không theo chữ trong file', async () => {
  const [first, second] = workspaces(1);
  const all = [first, { ...second, name: 'chữ trong file', scratch: true }];
  open({ now: { values: [value({})], workspaces: all } as ScanReport });
  expect(await screen.findByText(/^2 chỗ · Kho một, Khu nháp · /)).toBeInTheDocument();
  await userEvent.click(button(/^GitHub token/));
  expect(await screen.findByText('Khu nháp')).toBeInTheDocument();
  act(() =>
    useScanPage.setState({
      job: 'j',
      isHistory: false,
      progress: { done: 0, total: 2, workspace: 'k' },
    }),
  );
  expect(await screen.findByText('Đang quét Khu nháp (1/2)')).toBeInTheDocument();
});

test('khóa trong mẫu header thì mở đúng mẫu để sửa, app không tự cất', async () => {
  const inPreset: ScanPlace = {
    ...place('w', 's1post.yaml'),
    name: 'Kênh web',
    pointer: '',
    field: 'X-Api-Key',
  };
  const header = (name: string, value: string) => ({ name, value, description: '', enabled: true });
  const engine = open(
    { now: { values: [value({ places: 1, workspaces: ['w'] })], workspaces: workspaces(1) } },
    {
      'scan.places': () => [inPreset],
      'presets.list': () => [
        { id: 'p1', name: 'Kênh app', headers: [header('X-Api-Key', '{{khóa}}')] },
        { id: 'p2', name: 'Kênh web', headers: [header('X-Api-Key', 'viết thẳng')] },
      ],
    },
  );
  await userEvent.click(await screen.findByRole('button', { name: /^GitHub token/ }));
  expect(await screen.findByText('Mẫu header “Kênh web”')).toBeInTheDocument();
  expect(screen.getByText('Header X-Api-Key')).toBeInTheDocument();
  await userEvent.click(button('Cất vào biến bí mật'));
  expect(
    await screen.findByText(
      '1 chỗ nằm trong code của mock, mẫu header, chú thích hoặc file đang hỏng, hãy sửa tay',
    ),
  ).toBeInTheDocument();
  expect(engine.paramsOf('scan.move')).toEqual([]);
  await userEvent.click(button('Mở Kênh web'));
  const dialog = await screen.findByRole('dialog', { name: 'Sửa mẫu header' });
  expect(within(dialog).getByRole('textbox', { name: 'Tên mẫu' })).toHaveValue('Kênh web');
});
