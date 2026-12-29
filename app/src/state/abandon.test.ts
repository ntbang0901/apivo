import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { TreeView, WorkspaceInfo } from '@/engine/api';
import { fakeEngine } from '../../tests/engine';
import { recall, remember } from './memory';
import { readOwn, writeOwn } from './own';
import { abandonOpening, createWorkspace, openWorkspace, useSession } from './session';

const info = (name: string): WorkspaceInfo => ({
  id: name,
  path: `/nha/${name}`,
  name,
  scratch: false,
  manifest: 'apivo.yaml',
  description: '',
  environment: null,
  sharedLook: null,
  ownLook: null,
});

let arrive: (workspace: WorkspaceInfo) => void;
let engine: ReturnType<typeof fakeEngine>;

beforeEach(() => {
  useSession.setState({ phase: 'welcome', workspace: null, opening: null, problem: null });
  engine = fakeEngine({
    'workspace.open': ({ path }) =>
      path === '/nha/cham'
        ? new Promise<WorkspaceInfo>((resolve) => {
            arrive = resolve;
          })
        : info('nhanh'),
    'workspace.list': () => [],
    'workspace.tree': () => ({ collections: [], environments: [], mocks: [], nodes: {} }),
    'state.all': () => ({ app: {}, workspace: {} }),
    'draft.list': () => ({}),
  });
});

describe('abandoning a hung open', () => {
  it('abandoning while the tree is being read returns to the welcome screen, and finishing does not pull you back', async () => {
    let read: (tree: TreeView) => void = () => {};
    engine = fakeEngine({
      'workspace.open': () => info('kho'),
      'workspace.list': () => [],
      'workspace.tree': () =>
        new Promise<TreeView>((resolve) => {
          read = resolve;
        }),
      'state.all': () => ({ app: {}, workspace: {} }),
      'draft.list': () => ({}),
    });
    useSession.setState({ phase: 'starting' });
    const slow = openWorkspace('/nha/kho');
    await vi.waitFor(() => expect(useSession.getState().phase).toBe('starting'));
    await vi.waitFor(() => expect(engine.paramsOf('workspace.tree')).toHaveLength(1));
    abandonOpening();
    expect(await slow).toBe(false);
    await vi.waitFor(() => expect(useSession.getState().phase).toBe('welcome'));
    read({ collections: [], environments: [], mocks: [], nodes: {} });
    await vi.waitFor(() => expect(engine.paramsOf('workspace.close')).toHaveLength(1));
    expect(useSession.getState().workspace).toBeNull();
  });

  it('another workspace opens at once, and the late one is given back', async () => {
    const slow = openWorkspace('/nha/cham');
    await Promise.resolve();
    expect(useSession.getState().opening).toBe('/nha/cham');
    abandonOpening();
    expect(await slow).toBe(false);
    expect(useSession.getState().opening).toBeNull();

    expect(await openWorkspace('/nha/nhanh')).toBe(true);
    arrive(info('cham'));
    await new Promise((done) => setTimeout(done));
    expect(useSession.getState().workspace?.name).toBe('nhanh');
    expect(engine.calls.filter(({ method }) => method === 'workspace.close')).toEqual([
      expect.objectContaining({ workspace: 'cham' }),
    ]);
  });

  it('abandoned during startup, the hung folder is not reopened next time', async () => {
    remember('lastWorkspace', '/nha/cham', 'app');
    useSession.setState({ phase: 'starting' });
    const slow = openWorkspace('/nha/cham');
    await Promise.resolve();
    abandonOpening();
    await slow;
    expect(recall('lastWorkspace', null, 'app')).toBeNull();
  });

  it('when this window remembers the hung folder and another remembers a different one, only the hung one is forgotten', async () => {
    remember('lastWorkspace', '/nha/nhanh', 'app');
    writeOwn('lastWorkspace', '/nha/cham');
    useSession.setState({ phase: 'starting' });
    const slow = openWorkspace('/nha/cham');
    await Promise.resolve();
    abandonOpening();
    await slow;
    expect(readOwn('lastWorkspace')).toBeNull();
    expect(recall('lastWorkspace', null, 'app')).toBe('/nha/nhanh');
  });

  it('abandoning a switch to another workspace keeps the remembered one', async () => {
    remember('lastWorkspace', '/nha/nhanh', 'app');
    const slow = openWorkspace('/nha/cham');
    await Promise.resolve();
    abandonOpening();
    await slow;
    expect(recall('lastWorkspace', null, 'app')).toBe('/nha/nhanh');
  });

  it('a moved folder that never finishes opening can be abandoned', async () => {
    useSession.setState({ phase: 'open', workspace: info('nhanh') });
    engine.emit({ type: 'workspaceMoved', path: '/nha/cham' });
    await vi.waitFor(() => expect(useSession.getState().opening).toBe('/nha/cham'));
    abandonOpening();
    expect(await openWorkspace('/nha/khac')).toBe(true);
  });

  it('creating on an unresponsive drive can be abandoned, and the next open need not wait', async () => {
    let made: (workspace: WorkspaceInfo) => void = () => {};
    engine = fakeEngine({
      'workspace.create': () =>
        new Promise<WorkspaceInfo>((resolve) => {
          made = resolve;
        }),
      'workspace.open': () => info('nhanh'),
      'workspace.list': () => [],
      'workspace.tree': () => ({ collections: [], environments: [], mocks: [], nodes: {} }),
      'state.all': () => ({ app: {}, workspace: {} }),
      'draft.list': () => ({}),
    });
    const stuck = createWorkspace('/o-mang/moi', 'Mới');
    await vi.waitFor(() => expect(engine.paramsOf('workspace.create')).toHaveLength(1));
    abandonOpening();
    expect(await stuck).toBe(false);
    expect(await openWorkspace('/nha/nhanh')).toBe(true);
    made(info('moi'));
    await vi.waitFor(() => expect(engine.paramsOf('workspace.close')).toHaveLength(1));
    expect(useSession.getState().workspace?.name).toBe('nhanh');
  });
});
