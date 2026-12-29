import { beforeEach, expect, test, vi } from 'vitest';
import type { Doc, Envelope, WorkspaceInfo } from '@/engine/api';
import { connect } from '@/engine/client';
import { type FakeEngine, fakeEngine } from '../../tests/engine';
import { appSettings } from '../../tests/world';
import { blankRequest } from './blank';
import { docOf, editDoc, useDocs } from './docs';
import { writeNow } from './later';
import { recall, remember } from './memory';
import { closeWorkspace, createWorkspace, openWorkspace, start, useSession } from './session';
import { useTree } from './tree';
import { activeEnvironment, chooseEnvironment } from './variables';

const info = (path: string, change: Partial<WorkspaceInfo> = {}): WorkspaceInfo => ({
  id: path,
  path,
  name: path,
  manifest: 'apivo.yaml',
  description: '',
  environment: null,
  sharedLook: null,
  ownLook: null,
  scratch: false,
  ...change,
});

/** The folders now on disk, and the state whichever window wrote last wins. */
function onDisk(folders: Record<string, WorkspaceInfo>, app: Record<string, string> = {}) {
  const node = (id: string) => ({ id, kind: 'environment', name: id, parent: null, children: [] });
  return fakeEngine({
    'workspace.open': ({ path }) => {
      const found = folders[path];
      if (!found) throw new Error('folder not found');
      return found;
    },
    'workspace.info': () => folders[useSession.getState().workspace?.path ?? ''] as WorkspaceInfo,
    'state.all': () => ({ app, workspace: { tab: 'chung' } }),
    'settings.get': () => appSettings(),
    'draft.list': () => ({}),
    'workspace.tree': () =>
      ({
        collections: [],
        environments: ['dev', 'prod'],
        nodes: { dev: node('dev'), prod: node('prod') },
      }) as never,
    'workspace.list': () => [],
  });
}

const now = () => useSession.getState();

beforeEach(async () => {
  await writeNow();
  sessionStorage.clear();
  useSession.setState({ phase: 'starting', workspace: null, lost: false, problem: null });
});

function type(engine: FakeEngine): void {
  engine.calls.length = 0;
  const doc: Doc = { kind: 'request', ...blankRequest() };
  useDocs.setState({
    docs: { r: { id: 'r', doc, saved: null, parent: null, dirty: false, outside: null } },
  });
  editDoc<'request'>('r', { url: 'https://a.test' });
}

const writes = (engine: FakeEngine) =>
  engine.calls
    .filter(({ method }) => /^(draft|state)\.s/.test(method))
    .map(({ method, workspace }) => [method, workspace]);

test('switching workspaces writes what was just typed into the old one first', async () => {
  const engine = onDisk({ '/cu': info('/cu'), '/moi': info('/moi') });
  await openWorkspace('/cu');
  await writeNow();
  type(engine);
  remember('tab', 'r');
  await openWorkspace('/moi');

  expect(writes(engine)).toEqual([
    ['draft.save', '/cu'],
    ['state.set', '/cu'],
  ]);
  const closed = engine.calls.findIndex(({ method }) => method === 'workspace.close');
  const saved = engine.calls.findIndex(({ method }) => method === 'draft.save');
  expect(saved).toBeLessThan(closed);
});

test('pressing two workspaces in a row stays on the later one without mixing their data', async () => {
  const engine = onDisk({ '/cu': info('/cu'), '/a': info('/a'), '/b': info('/b') });
  await openWorkspace('/cu');
  engine.calls.length = 0;
  await Promise.all([openWorkspace('/a'), openWorkspace('/b')]);
  expect(now().workspace?.path).toBe('/b');
  const asked = engine.calls.filter(({ method }) => method === 'workspace.tree');
  expect(asked.map(({ workspace }) => workspace)).toEqual(['/a', '/b']);
  const firstOfB = engine.calls.findIndex(({ workspace }) => workspace === '/b');
  expect(engine.calls.findLastIndex(({ workspace }) => workspace === '/a')).toBeLessThan(firstOfB);
});

test('says what is opening, and stops saying so on success or failure', async () => {
  onDisk({ '/a': info('/a') });
  const seen = new Set<string | null>();
  const stop = useSession.subscribe((state) => seen.add(state.opening));
  await openWorkspace('/a');
  expect([...seen]).toContain('/a');
  expect(now().opening).toBeNull();
  await openWorkspace('/mat');
  stop();
  expect([...seen]).toContain('/mat');
  expect(now().opening).toBeNull();
});

test('a file added from outside just as the workspace opens still shows in the tree', async () => {
  let onDrafts: (() => void) | undefined;
  let send = (_: Envelope) => {};
  let collections = ['a'];
  connect({
    call: async (_, method) => {
      if (method === 'workspace.open') return info('/a') as never;
      if (method === 'workspace.tree') return { collections, environments: [], nodes: {} } as never;
      if (method === 'draft.list') await new Promise<void>((done) => (onDrafts = done));
      if (method === 'settings.get') return appSettings() as never;
      return (method === 'workspace.list' ? [] : {}) as never;
    },
    listen: (handler) => {
      send = handler;
      return () => {};
    },
    blobUrl: (name) => name,
  });
  await start();
  const opening = openWorkspace('/a');
  await vi.waitFor(() => expect(onDrafts).toBeDefined());
  collections = ['a', 'b'];
  const event = { type: 'itemsChanged', added: ['b'], changed: [], removed: [], moved: false };
  send({ workspace: '/a', event } as Envelope);
  onDrafts?.();
  await opening;
  await vi.waitFor(() => expect(useTree.getState().collections).toEqual(['a', 'b']));
});

test('a read of the new workspace failing midway returns to the welcome screen, not a white window', async () => {
  fakeEngine({
    'workspace.create': () => info('/a'),
    'workspace.tree': () => {
      throw new Error('hỏng ổ đĩa');
    },
    'workspace.list': () => {
      throw new Error('hỏng ổ đĩa');
    },
  });
  await expect(createWorkspace('/a', 'A')).rejects.toThrow('hỏng');
  expect(now()).toMatchObject({ phase: 'welcome', problem: 'Hỏng ổ đĩa' });
});

test('a new workspace failing to open keeps you where you were, typed text intact', async () => {
  const engine = onDisk({ '/cu': info('/cu') });
  await openWorkspace('/cu');
  type(engine);
  expect(await openWorkspace('/mat')).toBe(false);
  expect(now()).toMatchObject({ phase: 'open', workspace: { path: '/cu' } });
  expect(docOf('r')?.doc).toMatchObject({ url: 'https://a.test' });
  expect(engine.paramsOf('workspace.close')).toEqual([]);
});

test('a last workspace that no longer exists returns to the welcome screen and says why', async () => {
  onDisk({}, { lastWorkspace: '/mat' });
  await start();
  expect(now()).toMatchObject({ phase: 'welcome', problem: 'Folder not found' });
});

test('each window stays on its workspace even if another window opened something else', async () => {
  onDisk({ '/a': info('/a'), '/b': info('/b') }, { lastWorkspace: '/b' });
  await start('/a');
  expect(now().workspace?.path).toBe('/a');
  remember('tab', 'rieng');
  // Reloading the page: nobody names a folder any more, only what this window remembered.
  useSession.setState({ phase: 'starting', workspace: null });
  await start();
  expect(now().workspace?.path).toBe('/a');
  expect(recall('tab', '')).toBe('rieng');
  // Moving to another workspace does not take this workspace's tabs along.
  await openWorkspace('/b');
  expect(recall('tab', '')).toBe('chung');
});

test('the default environment is only used when the user chose none in this workspace', async () => {
  onDisk({ '/a': info('/a', { environment: 'dev' }), '/b': info('/b') });
  await openWorkspace('/a');
  expect(activeEnvironment()).toBe('dev');
  chooseEnvironment(null);
  await openWorkspace('/b');
  await openWorkspace('/a');
  expect(activeEnvironment()).toBeNull();
});

test('a moved folder is reported while typed text is kept, and the report ends when it returns', async () => {
  const engine = onDisk({ '/a': info('/a') });
  await openWorkspace('/a');
  type(engine);
  engine.emit({ type: 'workspaceLost' });
  expect(now()).toMatchObject({ phase: 'open', lost: true });
  expect(docOf('r')?.doc).toMatchObject({ url: 'https://a.test' });
  engine.emit({ type: 'workspaceChanged' });
  await vi.waitFor(() => expect(now().lost).toBe(false));
});

test('pointing at the folder opens it at once from the new place', async () => {
  const engine = onDisk({ '/a': info('/a'), '/moi/a': info('/moi/a', { id: '/a' }) });
  await openWorkspace('/a');
  engine.emit({ type: 'workspaceLost' });
  engine.emit({ type: 'workspaceMoved', path: '/moi/a' });
  await vi.waitFor(() => expect(now().workspace?.path).toBe('/moi/a'));
  expect(now().lost).toBe(false);
});

test('a deleted workspace returns to the welcome screen and is not reopened next time', async () => {
  const engine = onDisk({ '/a': info('/a') });
  await openWorkspace('/a');
  engine.emit({ type: 'workspaceRemoved' });
  await vi.waitFor(() => expect(now().phase).toBe('welcome'));
  await writeNow();
  expect(engine.paramsOf('state.set')).toContainEqual({
    key: 'lastWorkspace',
    value: null,
    app: true,
  });
});

test('closing a workspace finishes writing before closing', async () => {
  const engine = onDisk({ '/a': info('/a') });
  await openWorkspace('/a');
  await writeNow();
  type(engine);
  await closeWorkspace();
  expect(engine.calls.map(({ method }) => method).slice(0, 2)).toEqual([
    'draft.save',
    'workspace.close',
  ]);
  expect(now().workspace).toBeNull();
});
