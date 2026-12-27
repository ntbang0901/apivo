import { beforeEach, describe, expect, it } from 'vitest';
import type { WorkspaceInfo } from '@/engine/api';
import { fakeEngine } from '../../tests/engine';
import { abandonOpening, openWorkspace, useSession } from './session';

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
});
