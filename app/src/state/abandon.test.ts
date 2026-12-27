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

describe('bỏ một lượt mở treo', () => {
  it('đang đọc cây mà bỏ thì về màn chào, và đọc xong cũng không bị kéo lại', async () => {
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

  it('mở được workspace khác ngay, và cái tới muộn được trả lại', async () => {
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

  it('lúc mở app mà bỏ thì lần sau không tự mở lại thư mục treo', async () => {
    remember('lastWorkspace', '/nha/cham', 'app');
    useSession.setState({ phase: 'starting' });
    const slow = openWorkspace('/nha/cham');
    await Promise.resolve();
    abandonOpening();
    await slow;
    expect(recall('lastWorkspace', null, 'app')).toBeNull();
  });

  it('cửa sổ này nhớ thư mục treo còn cửa sổ khác nhớ thư mục khác thì chỉ quên cái treo', async () => {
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

  it('bỏ lượt chuyển sang workspace khác thì workspace đang nhớ vẫn còn', async () => {
    remember('lastWorkspace', '/nha/nhanh', 'app');
    const slow = openWorkspace('/nha/cham');
    await Promise.resolve();
    abandonOpening();
    await slow;
    expect(recall('lastWorkspace', null, 'app')).toBe('/nha/nhanh');
  });

  it('thư mục bị dời mà mở chỗ mới mãi không xong thì bỏ được', async () => {
    useSession.setState({ phase: 'open', workspace: info('nhanh') });
    engine.emit({ type: 'workspaceMoved', path: '/nha/cham' });
    await vi.waitFor(() => expect(useSession.getState().opening).toBe('/nha/cham'));
    abandonOpening();
    expect(await openWorkspace('/nha/khac')).toBe(true);
  });

  it('tạo workspace ở ổ không trả lời thì bỏ được, lượt mở sau không phải chờ nó', async () => {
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
