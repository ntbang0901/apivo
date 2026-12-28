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
  expect(await screen.findByText('Never scanned')).toBeInTheDocument();
  report.now = { values: [], workspaces: workspaces(Date.now()) };
  await userEvent.click(button('Scan every workspace'));
  expect(await screen.findByText('No plain-text secrets found')).toBeInTheDocument();
  expect(screen.getByText(/5 items in 2 workspaces/)).toBeInTheDocument();
  expect(screen.getByText('/x: mất')).toBeInTheDocument();
  expect(engine.paramsOf('scan.run')).toHaveLength(1);
});

test('gom theo giá trị, mở ra thấy chỗ, cất vào biến ở từng workspace', async () => {
  const engine = open({ now: { values: [value({})], workspaces: workspaces(1) } });
  const list = await screen.findByRole('list', { name: 'Exposed secrets' });
  expect(
    within(list).getByText('2 places · Kho một, Kho hai · Header Authorization in “Request r”'),
  ).toBeInTheDocument();
  expect(within(list).getByText('Likely')).toBeInTheDocument();
  await userEvent.click(button(/^GitHub token/));
  expect(await screen.findByText('Request s')).toBeInTheDocument();
  expect(screen.getByText(/^First seen .+, last seen .+\.$/)).toBeInTheDocument();
  await userEvent.click(button('Move to a secret variable'));
  expect(await screen.findByText('Kept in github_pat, replaced 2 places')).toBeInTheDocument();
  const spot = (item: string) => [{ item, pointer: '/headers/0/value', from: 6 }];
  expect(engine.paramsOf('scan.move')).toEqual([
    { drafts: [], places: spot('r'), target: { kind: 'variable' } },
    { root: '/k', drafts: [], places: spot('s'), target: { kind: 'variable' } },
  ]);
  await userEvent.click(button('Undo'));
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
  expect(await screen.findByText(/revoke the key or change the password/)).toBeInTheDocument();
  expect(screen.getByText('Moved, not revoked')).toBeInTheDocument();
  expect(screen.queryByText('xx_••••••11')).not.toBeInTheDocument();
  expect(screen.getByRole('radio', { name: 'To resolve (2)' })).toBeChecked();
  await userEvent.click(screen.getByRole('checkbox', { name: 'Select all' }));
  expect(screen.getByText('2 selected')).toBeInTheDocument();
  await userEvent.click(button('Mark…'));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Key revoked' }));
  expect(engine.paramsOf('scan.mark')).toEqual([
    { keys: ['b', 'a'], status: 'revoked', reason: '' },
  ]);
});

test('tìm trong lịch sử Git thì nói thấy bao nhiêu giá trị từng được commit', async () => {
  const report = { now: { values: [], workspaces: workspaces(1) } as ScanReport };
  const engine = open(report);
  await userEvent.click(await screen.findByRole('button', { name: 'Search Git history' }));
  report.now = { values: [value({ committed: true, places: 0 })], workspaces: workspaces(1) };
  expect(await screen.findByText('Found 1 value that had been committed')).toBeInTheDocument();
  expect(engine.paramsOf('scan.history')).toHaveLength(1);
});

test('hộp mẫu riêng cho xem app đã nhận sẵn những loại nào', async () => {
  open({ now: { values: [], workspaces: workspaces(1) } });
  await userEvent.click(await screen.findByRole('button', { name: 'Custom patterns…' }));
  await userEvent.click(await screen.findByText('The app already knows 2 kinds of keys'));
  expect(screen.getByText('AWS access key ID')).toBeVisible();
  await userEvent.keyboard('{Escape}');
});

test('giá trị chỉ còn trong lịch sử vẫn bỏ qua được, chấp nhận rồi thì thôi là việc phải làm', async () => {
  const values = [
    value({ committed: true, places: 0, workspaces: [], example: null }),
    value({ key: 'b', masked: 'sk_••••••99', committed: true, status: 'accepted' }),
  ];
  const engine = open({ now: { values, workspaces: workspaces(1) } });
  expect(await screen.findByRole('radio', { name: 'To resolve (1)' })).toBeChecked();
  await userEvent.click(button('Actions'));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Not a secret…' }));
  expect(await screen.findByText(/only this machine remembers/)).toBeInTheDocument();
  await userEvent.click(button('Ignore this value'));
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
  await userEvent.click(await screen.findByRole('button', { name: 'Move to a secret variable' }));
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
  const keep = await screen.findByRole('button', { name: 'Move to a secret variable' });
  await userEvent.dblClick(keep);
  expect(keep).toBeDisabled();
  act(() => finish());
  expect(await screen.findAllByText('Kept in khoa, replaced 1 place')).not.toHaveLength(0);
  expect(engine.paramsOf('scan.move')).toHaveLength(1);
});

test('khu nháp mang tên theo ngôn ngữ đang chọn, không theo chữ trong file', async () => {
  const [first, second] = workspaces(1);
  const all = [first, { ...second, name: 'chữ trong file', scratch: true }];
  open({ now: { values: [value({})], workspaces: all } as ScanReport });
  expect(await screen.findByText(/^2 places · Kho một, Scratch space · /)).toBeInTheDocument();
  await userEvent.click(button(/^GitHub token/));
  expect(await screen.findByText('Scratch space')).toBeInTheDocument();
  act(() =>
    useScanPage.setState({
      job: 'j',
      isHistory: false,
      progress: { done: 0, total: 2, workspace: 'k' },
    }),
  );
  expect(await screen.findByText('Scanning Scratch space (1/2)')).toBeInTheDocument();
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
  expect(await screen.findByText('Header preset “Kênh web”')).toBeInTheDocument();
  expect(screen.getByText('Header X-Api-Key')).toBeInTheDocument();
  await userEvent.click(button('Move to a secret variable'));
  expect(
    await screen.findByText(
      '1 place is in mock code, header presets, comments or broken files, edit by hand',
    ),
  ).toBeInTheDocument();
  expect(engine.paramsOf('scan.move')).toEqual([]);
  await userEvent.click(button('Open Kênh web'));
  const dialog = await screen.findByRole('dialog', { name: 'Edit header preset' });
  expect(within(dialog).getByRole('textbox', { name: 'Preset name' })).toHaveValue('Kênh web');
});
