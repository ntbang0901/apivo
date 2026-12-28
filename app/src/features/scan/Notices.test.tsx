import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { ScanFinding, ScanMode } from '@/engine/api';
import { settleConflict } from '@/shell/conflict';
import { blankRequest } from '@/state/blank';
import { amendItem, docOf, editDoc, saveDoc } from '@/state/docs';
import { useSession } from '@/state/session';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { scan } from '.';
import { ScanNotices } from './Notices';
import { useScan } from './state';

const finding: ScanFinding = {
  item: 'r',
  pointer: '/headers/0/value',
  from: 0,
  to: 10,
  rule: 'github-pat',
  label: 'GitHub token',
  confidence: 'high',
  masked: 'ghp_••••••2X',
  field: 'Authorization',
};

beforeEach(() => {
  useSession.setState({ workspace: null });
  useScan.setState({ found: {}, problem: null, later: new Set() });
});

/** Một request đang mở, và phần ruột thấy những chỗ mà `found` đang trả. */
function open(
  mode: ScanMode,
  found: { now: ScanFinding[] },
  more: Parameters<typeof fakeEngine>[0] = {},
) {
  const engine = fakeEngine({
    'scan.settings': () => ({ mode, inGit: true, active: true }),
    'scan.check': () => ({ findings: found.now, problem: null }),
    'scan.ignore': () => {
      found.now = [];
      return null;
    },
    'scan.move': () => {
      found.now = [];
      return { moved: [{ name: 'github_pat', places: 1 }], items: [], left: [], undo: '1' };
    },
    'item.save': () => ({ revision: '2' }),
    ...more,
  });
  const request = { kind: 'request' as const, ...blankRequest({ name: 'Sách' }) };
  fillWorld([{ id: 'r', doc: request, open: true }]);
  useSession.setState({ workspace: { id: 'w', path: '/w', name: 'W' } as never });
  render(
    <>
      <ScanNotices id="r" />
      <DialogHost />
      <ToastHost />
    </>,
  );
  return engine;
}

const button = (name: string) => screen.getByRole('button', { name });
const title = () => screen.findByText('Header Authorization holds GitHub token');

test('nhắc chỗ đang có khóa và cất vào biến bằng một nút', async () => {
  expect(scan.editorNotices).toHaveLength(1);
  const engine = open('auto', { now: [finding] });
  await title();
  expect(screen.getByText('ghp_••••••2X')).toBeInTheDocument();
  expect(screen.getByText(/This file goes into Git/)).toBeInTheDocument();
  await userEvent.click(button('Move to a secret variable'));
  expect(await screen.findByText('Kept in github_pat, replaced 1 place')).toBeInTheDocument();
  expect(engine.paramsOf('scan.move')).toEqual([
    {
      drafts: [],
      places: [{ item: 'r', pointer: '/headers/0/value', from: 0 }],
      target: { kind: 'variable' },
    },
  ]);
});

test('để sau thì cất lời nhắc, còn không phải bí mật thì ghi lại', async () => {
  const found = {
    now: [finding, { ...finding, pointer: '/url', field: '', masked: 'ghp_••••••9Z' }],
  };
  const engine = open('auto', found);
  await title();
  await userEvent.click(screen.getAllByRole('button', { name: 'Later' })[0] as HTMLElement);
  expect(screen.queryByText('Header Authorization holds GitHub token')).toBeNull();
  await userEvent.click(button('Not a secret'));
  await waitFor(() => expect(engine.paramsOf('scan.ignore')).toHaveLength(1));
  expect(engine.paramsOf('scan.ignore')[0]?.places).toEqual([
    { item: 'r', pointer: '/url', from: 0 },
  ]);
  await waitFor(() => expect(screen.queryByRole('status', { name: '' })).toBeDefined());
});

test('ở mức chặn thì chưa xử lý là chưa ghi vào file, chữ vẫn còn', async () => {
  const found = { now: [finding] };
  const engine = open('block', found);
  await title();
  editDoc<'request'>('r', { url: 'https://a.vn' });
  expect(await saveDoc('r')).toBe('blocked');
  expect(engine.paramsOf('item.save')).toEqual([]);
  found.now = [];
  expect(await saveDoc('r')).toBe('saved');
  expect(engine.paramsOf('item.save')).toHaveLength(1);
});

test('đang chặn thì file đụng nhau cũng không ghi khóa ra, dù giữ bản nào', async () => {
  const theirs = { kind: 'request' as const, ...blankRequest({ name: 'Sách' }) };
  const engine = open(
    'block',
    { now: [finding] },
    {
      'item.compare': () => ({ mine: '', theirs: '', hidden: false }),
      'item.reconcile': ({ mine }) => ({ doc: mine, theirs, revision: '9', conflicts: ['url'] }),
    },
  );
  await title();
  editDoc<'request'>('r', { url: 'https://cua-toi.vn' });

  for (const choice of ['Save mine as a new request', 'Keep mine']) {
    const settled = settleConflict('r');
    await userEvent.click(await screen.findByRole('button', { name: choice }));
    expect(await settled).toBe(false);
    expect(docOf('r')?.doc).toMatchObject({ url: 'https://cua-toi.vn' });
  }
  expect(engine.paramsOf('item.create')).toEqual([]);
  expect(engine.paramsOf('item.save')).toEqual([]);
  expect(
    screen.getAllByText(/so it was not written to the file|Not written to the file because/).length,
  ).toBeGreaterThan(0);
});

test('không đọc được danh sách bỏ qua thì nói ra, không im lặng', async () => {
  const problem = 'file .s1post-scan hỏng. Sửa hoặc xóa file rồi làm lại';
  open('auto', { now: [] }, { 'scan.check': () => ({ findings: [finding], problem }) });
  await title();
  expect(screen.getByText(problem, { exact: false })).toBeInTheDocument();
});

test('đang chặn: nói đúng khóa đã nằm trong file hay mới chỉ ở bản đang sửa', async () => {
  open('block', { now: [finding] });
  await title();
  expect(screen.getByText(/It is already in the file/)).toBeInTheDocument();
  editDoc<'request'>('r', { url: 'https://a.vn' });
  expect(
    await screen.findByText('Your changes are not written to the file until this is resolved.'),
  ).toBeInTheDocument();
});

test('nhiều chỗ thì mỗi lúc nhắc một chỗ để không che ô đang sửa', async () => {
  const own = {
    ...finding,
    pointer: '/url',
    field: '',
    rule: 'custom',
    label: 'Token nội bộ',
    masked: '••••••',
  };
  open('warn', { now: [own, finding] });
  await screen.findByText('URL holds a value matching the pattern “Token nội bộ”');
  expect(screen.queryByText('Header Authorization holds GitHub token')).toBeNull();
  expect(screen.getByText(/1 more place/)).toBeInTheDocument();
  await userEvent.click(button('Later'));
  expect(await title()).toBeInTheDocument();
  expect(screen.queryByText(/more/)).toBeNull();
});

test('cất vào két một khóa khớp mẫu riêng thì tên gợi ý lấy theo ô chứa nó', async () => {
  const own = { ...finding, rule: 'custom', label: 'Token nội bộ', field: 'X-Api-Key' };
  open('warn', { now: [own] });
  await userEvent.click(await screen.findByRole('button', { name: 'Other ways to resolve it' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Move to the vault…' }));
  const name = await screen.findByRole('textbox', { name: 'Name in the vault' });
  expect(name).toHaveValue('x-api-key');
  // Escape bấm trước lúc hộp nhận con trỏ thì rơi ra ngoài, hộp còn mở sang test sau.
  await waitFor(() => expect(name).toHaveFocus());
  await userEvent.keyboard('{Escape}');
  await waitFor(() => expect(name).not.toBeInTheDocument());
});

test('bấm nhầm “Không phải bí mật” thì hoàn tác được', async () => {
  const found = { now: [finding] };
  const engine = open('auto', found);
  await title();
  await userEvent.click(button('Not a secret'));
  await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
  expect(engine.paramsOf('scan.ignore').map(({ undo }) => undo)).toEqual([undefined, true]);
});

test('đang chặn thì phần ghi thẳng vào file, như ví dụ, cũng không được mang thêm khóa', async () => {
  const more = {
    'item.read': () => ({ doc: docOf('r')?.saved?.doc, revision: '1' }) as never,
    'scan.check': ({ items }: { items: { doc?: unknown }[] }) => {
      const tags = (items[0]?.doc as { tags?: string[] } | undefined)?.tags ?? [];
      return { findings: tags.map(() => finding), problem: null };
    },
  };
  const engine = open('block', { now: [] }, more);
  await waitFor(() => expect(useScan.getState().settings?.mode).toBe('block'));
  const tag = (tags: string[]) => amendItem<'request'>('r', (doc) => ({ ...doc, tags }));
  await expect(tag(['khóa'])).rejects.toThrow(/blocks writing those to files/);
  expect(engine.paramsOf('item.save')).toEqual([]);
  await tag([]);
  expect(engine.paramsOf('item.save')).toHaveLength(1);
});

test('dataset không mời cất vào két, vì câu SQL không đọc được từ két', async () => {
  const query = { ...finding, item: 'd', pointer: '/views/0/query', field: 'tra khóa' };
  open('auto', { now: [] });
  const view = { id: 'v1', name: 'tra khóa', description: '', query: 'SELECT 1' };
  const doc = { kind: 'dataset' as const, name: 'Đối soát', description: '' };
  fillWorld([{ id: 'd', doc: { ...doc, sources: [], views: [view] }, open: true }]);
  render(<ScanNotices id="d" />);
  useScan.setState({ found: { d: [query] } });
  expect(await screen.findByText('SQL query holds GitHub token')).toBeInTheDocument();
  await userEvent.click(button('Other ways to resolve it'));
  expect(await screen.findByRole('menuitem', { name: /exposed secrets/i })).toBeInTheDocument();
  expect(screen.queryByRole('menuitem', { name: 'Move to the vault…' })).toBeNull();
});

test('khóa trong code của mock thì không mời cất, vì code không đọc được biến bí mật hay két', async () => {
  open('auto', { now: [{ ...finding, pointer: '/scenarios/0/code', field: '' }] });
  expect(await screen.findByText('Code holds GitHub token')).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Move to a secret variable' })).toBeNull();
  await userEvent.click(button('Other ways to resolve it'));
  expect(await screen.findByRole('menuitem', { name: 'Open exposed secrets' })).toBeVisible();
  expect(screen.queryByRole('menuitem', { name: 'Move to the vault…' })).toBeNull();
});
