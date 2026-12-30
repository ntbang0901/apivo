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

describe('the sync status line', () => {
  it.each([
    [{ phase: 'offline', pending: 4 }, 'Offline, 4 unsent changes'],
    [{ phase: 'working', pending: 4 }, 'Sending 4 changes'],
    [{ phase: 'idle', pending: 2 }, '2 unsent changes'],
    [{ phase: 'signedOut', pending: 2 }, 'Signed out'],
    [{ phase: 'offline', questions: 2 }, '2 conflicts'],
    [{ phase: 'stopped', why: 'gone' }, 'Workspace not on server'],
    [{ phase: 'idle' }, 'Not synced yet'],
    [{ phase: 'idle', held: 2, syncedAt: noon }, 'Synced 12:00 PM, 2 waiting'],
  ] as const)('%o', (change, words) => {
    expect(statusOf(state(change)).text).toBe(words);
  });

  it('not connected, the status bar shows nothing', () => {
    fillWorld([]);
    useSync.setState({ state: state({ phase: 'off' }) });
    const { container } = render(<SyncStatus />);
    expect(container).toBeEmptyDOMElement();
  });
});

const invite = 'apivo://server?at=https://may-nhom:8443';
const fingerprint = 'ab'.repeat(32);

it('an unknown certificate requires comparing the fingerprint before asking the password, and a wrong password keeps what was typed', async () => {
  const engine = fakeEngine({
    'remote.peek': () => ({
      server: 's',
      address: 'https://may-nhom:8443/',
      pin: fingerprint,
      unconfirmed: true,
      known: null,
      browser: false,
      moved: null,
    }),
    'remote.signIn': () => Promise.reject(new Error('sai tên hoặc mật khẩu')),
  });
  fillWorld([]);
  render(<DialogHost />);
  void openConnect(invite);
  const next = await screen.findByRole('button', { name: 'Next' });
  await userEvent.click(next);
  expect(await screen.findByRole('checkbox', { name: 'The fingerprints match' })).not.toBeChecked();
  expect(next).toBeDisabled();
  await userEvent.click(screen.getByRole('checkbox', { name: 'The fingerprints match' }));
  await userEvent.click(next);
  await userEvent.type(await screen.findByRole('textbox', { name: 'Username' }), 'an');
  await userEvent.type(screen.getByLabelText('Password'), 'abc');
  await userEvent.click(screen.getByRole('button', { name: 'Sign in' }));
  expect(await screen.findByRole('alert')).toHaveTextContent('Sai tên hoặc mật khẩu');
  expect(screen.getByRole('textbox', { name: 'Username' })).toHaveValue('an');
  // Typing again overwrites the wrong password, without clicking to clear first.
  const secret = screen.getByLabelText<HTMLInputElement>('Password');
  await waitFor(() => expect(secret).toHaveFocus());
  expect([secret.selectionStart, secret.selectionEnd]).toEqual([0, 3]);
  expect(engine.paramsOf('remote.signIn')).toEqual([
    {
      server: 's',
      address: 'https://may-nhom:8443/',
      pin: fingerprint,
      login: 'an',
      password: 'abc',
      stay: true,
    },
  ]);
  // A mistyped address can be gone back to, with the old text intact.
  await userEvent.click(screen.getByRole('button', { name: 'Back' }));
  expect(screen.getByRole('textbox', { name: 'Invite link or server URL' })).toHaveValue(invite);
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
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

it('with several places you can move back and forth, choosing moves to the next, and it can be undone', async () => {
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
  expect(
    await screen.findByRole('dialog', { name: 'Resolve conflict in “Đăng nhập”' }),
  ).toBeVisible();
  expect(screen.getByText('1 of 2')).toBeVisible();
  // Just opened, the first button at the bottom of the dialog is focused: arrows must work from there.
  await waitFor(() => expect(screen.getByRole('button', { name: 'Keep current' })).toHaveFocus());
  await userEvent.keyboard('{ArrowRight}');
  expect(screen.getByRole('dialog', { name: 'Resolve conflict in “Untitled”' })).toBeVisible();
  await userEvent.keyboard('{ArrowLeft}');
  expect(screen.getByText('1 of 2')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Next conflict' }));
  expect(screen.getByRole('dialog', { name: 'Resolve conflict in “Untitled”' })).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Previous conflict' }));
  await userEvent.click(screen.getByRole('button', { name: 'Use other' }));
  expect(
    await screen.findByRole('dialog', { name: 'Resolve conflict in “Untitled”' }),
  ).toBeVisible();
  expect(engine.paramsOf('sync.answer')).toEqual([{ question: 'a', take: 'theirs' }]);
  await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
  await waitFor(() => expect(engine.paramsOf('sync.undoAnswer')).toEqual([{ undo: 'u-1' }]));
});

it('a question list arriving late still leaves the first button selected', async () => {
  let arrive = (_list: QuestionView[]) => {};
  const late = new Promise<QuestionView[]>((done) => {
    arrive = done;
  });
  fakeEngine({ 'sync.questions': () => late });
  fillWorld([]);
  useSync.setState({ state: state({ questions: 1 }) });
  render(<DialogHost />);
  void openQuestions();
  const dialog = await screen.findByRole('dialog', { name: 'Conflicts' });
  await waitFor(() => expect(dialog).toHaveFocus());
  await act(async () => arrive([question('a', 'Đăng nhập')]));
  await waitFor(() => expect(screen.getByRole('button', { name: 'Keep current' })).toHaveFocus());
});

it.each([
  [{ who: 'you' }, { who: 'person', name: 'Lan' }, 'Current version · yours', 'Lan’s version'],
  [
    { who: 'person', name: 'Lan' },
    { who: 'had' },
    'Current version · Lan’s',
    'Earlier version from this machine',
  ],
  [{ who: 'unknown' }, { who: 'unknown' }, 'Current version', 'Other version'],
] as const)(
  'each column says whose version it is and from when: %o %o',
  async (currentBy, otherBy, left, right) => {
    const asked = { ...question('a', 'Đăng nhập'), currentBy, otherBy };
    fakeEngine({ 'sync.questions': () => [asked] });
    fillWorld([]);
    useSync.setState({ state: state({ questions: 1 }) });
    render(<DialogHost />);
    void openQuestions();
    expect(await screen.findByText(`${left} · 2 minutes ago`)).toBeVisible();
    expect(screen.getByText(`${right} · 3 minutes ago`)).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Close' }));
  },
);

it("in the scratch area you can only download the team's workspace, not upload the scratch area", async () => {
  fakeEngine({
    'remote.peek': () => ({
      server: 's',
      address: 'https://may-nhom/',
      pin: null,
      unconfirmed: false,
      known: null,
      browser: false,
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
  await userEvent.click(await screen.findByRole('button', { name: 'Next' }));
  await userEvent.type(screen.getByLabelText('Username'), 'an');
  await userEvent.type(screen.getByLabelText('Password'), 'mat-khau-thu');
  await userEvent.click(screen.getByRole('button', { name: 'Sign in' }));
  expect(await screen.findByRole('button', { name: 'Download' })).toBeVisible();
  expect(screen.queryByText('Create on server')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
});

it("the open workspace's menu offers connecting to a server, then viewing sync once connected", () => {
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
  expect(labels('w')).toContain('Sync with a server…');
  // Another workspace is not open so it cannot be connected yet.
  expect(labels('khac')).not.toContain('Sync with a server…');
  useSync.setState({ state: state() });
  expect(labels('w')).toContain('Open Sync');
  expect(labels('w')).not.toContain('Sync with a server…');
});

it('recent rows that can be reversed have a button: restore deletions, view the previous version', async () => {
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
  await userEvent.click(await screen.findByRole('button', { name: 'Bring back Hai' }));
  expect(engine.paramsOf('trash.restore')).toEqual([{ id: 'rac-1' }]);
  await userEvent.click(screen.getByRole('button', { name: 'See the change history of Một' }));
  expect(engine.paramsOf('item.read')).toEqual([{ id: 'con' }]);
  expect(recall('sidePanel', null)).toBe('changes');
});

it('monitors and definition files deleted by another machine are restored their own way, then the button goes away', async () => {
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
  await userEvent.click(await screen.findByRole('button', { name: 'Bring back Nightly' }));
  expect(engine.paramsOf('monitor.restore')).toEqual([{ id: 'mon' }]);
  await waitFor(() =>
    expect(screen.queryByRole('button', { name: 'Bring back Nightly' })).not.toBeInTheDocument(),
  );
  await userEvent.click(screen.getByRole('button', { name: 'Bring back proto/shop.proto' }));
  expect(engine.paramsOf('sync.restoreFile')).toEqual([{ path: 'proto/shop.proto' }]);
  await waitFor(() =>
    expect(screen.queryByRole('button', { name: /^Bring back/ })).not.toBeInTheDocument(),
  );
  // They are not in the trash, so it does not offer to open the trash.
  expect(screen.queryByRole('button', { name: /trash/i })).not.toBeInTheDocument();
});

it('the dialog for vanished items names monitors and definition files properly', () => {
  expect(partKind('monitor')).toBe('Monitor');
  expect(partKind('file')).toBe('File');
  expect(partKind('grpc')).not.toBe(partKind('environment'));
});

it('clashes of monitors and definition files name the parts for readers, without showing keys', async () => {
  const of = (kind: string, fields: string[]) => ({ ...question('a', 'Nightly'), kind, fields });
  let list = [of('monitor', ['schedule', 'targets'])];
  fakeEngine({ 'sync.questions': () => list });
  fillWorld([]);
  useSync.setState({ state: state({ questions: 1 }) });
  render(<DialogHost />);
  void openQuestions();
  expect(await screen.findByText(/Edited on two machines: Schedule, Targets\./)).toBeVisible();
  // Only requests and environments can keep a second copy.
  expect(screen.queryByRole('button', { name: 'Keep both' })).not.toBeInTheDocument();
  list = [of('file', ['text'])];
  useSync.setState({ state: state({ questions: 2 }) });
  expect(await screen.findByText(/Edited on two machines: Content\./)).toBeVisible();
  list = [of('mock', ['files'])];
  useSync.setState({ state: state({ questions: 3 }) });
  expect(await screen.findByText(/Edited on two machines: Code and data\./)).toBeVisible();
});

it('hand merging sends along the text it started from, and a question just answered elsewhere is not merged', async () => {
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
  await userEvent.click(await screen.findByRole('button', { name: 'Merge manually' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Use merged version' }));
  const text = 'url: https://that\n';
  await waitFor(() =>
    expect(engine.paramsOf('sync.answer')).toEqual([
      { question: 'a', take: 'merged', from: text, text },
    ]),
  );
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

  void openQuestions();
  await screen.findByRole('button', { name: 'Merge manually' });
  list = [];
  await userEvent.click(screen.getByRole('button', { name: 'Merge manually' }));
  expect(await screen.findByText('No conflicts left')).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Use merged version' })).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Close' }));
});

it('an unknown address claiming to be a known server is said clearly before typing the password', async () => {
  fakeEngine({
    'remote.peek': () => ({
      server: 's',
      address: 'https://noi-khac/',
      pin: null,
      unconfirmed: false,
      known: 'may-nhom',
      browser: false,
      moved: { from: 'https://may-nhom/', workspaces: ['Kho', 'Đơn hàng'] },
    }),
  });
  fillWorld([]);
  render(<DialogHost />);
  void openConnect('noi-khac');
  await userEvent.click(await screen.findByRole('button', { name: 'Next' }));
  expect(await screen.findByText(/the one you added at https:\/\/may-nhom\//)).toBeVisible();
  expect(screen.getByText(/Kho, Đơn hàng will sync with this server/)).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
});

it('a failed disconnect does not report disconnected', async () => {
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
  await userEvent.click(await screen.findByRole('button', { name: 'Disconnect' }));
  await done;
  expect((await screen.findAllByText('Kho đang bận')).length).toBeGreaterThan(0);
  expect(screen.queryByText('Disconnected')).toBeNull();
});

it('an unreadable status makes the Sync section say why and offer a retry', async () => {
  let isBroken = true;
  fakeEngine({
    'sync.state': () =>
      isBroken ? Promise.reject(new Error('kho đang bận')) : state({ phase: 'off' }),
  });
  fillWorld([]);
  render(<SyncView />);
  expect(await screen.findByText('Kho đang bận')).toBeVisible();
  isBroken = false;
  await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
  expect(await screen.findByText('Not connected to a server')).toBeVisible();
  expect(screen.queryByText('Kho đang bận')).toBeNull();
});

it('pressing the status bar while it says an item vanished opens the Sync section, not the choice dialog', async () => {
  fakeEngine({ 'sync.questions': () => [question('a', 'Một')] });
  fillWorld([]);
  const removals = [{ id: 'x', kind: 'request', name: 'Hai' }];
  useSync.setState({
    state: state({ phase: 'stopped', why: 'removals', removals, questions: 1 }),
  });
  render(<SyncStatus />);
  render(<DialogHost />);
  await userEvent.click(screen.getByRole('button', { name: '1 missing item' }));
  expect(recall('sidebar', null)).toBe('sync');
  expect(screen.queryByRole('dialog')).toBeNull();
});
