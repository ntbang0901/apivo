import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import type { Api, KnownWorkspace } from '@/engine/api';
import { adoptPlatform, platform } from '@/platform';
import { fakeEngine } from '../../tests/engine';
import { known, opened } from '../../tests/workspaces';
import { appSettings } from '../../tests/world';
import { begin } from './arrivals';
import { blankCollection } from './blank';
import { useOpenedLink } from './links';
import { useSession } from './session';

type Tree = Api['workspace.tree']['result'];

const original = { ...platform };
const list = [known('hôm-qua'), known('cửa-hàng')];
let waiting: string[];
let signal: () => void;

/** The machine remembers last working in workspace `hôm-qua`. */
function computer(answers: Parameters<typeof fakeEngine>[0] = {}) {
  const node = { kind: 'collection', ...blankCollection('Đơn') };
  return fakeEngine({
    'state.all': () => ({ app: { lastWorkspace: '/du-an/hôm-qua' }, workspace: {} }),
    'settings.get': () => appSettings(),
    'workspace.list': (): KnownWorkspace[] => list,
    'workspace.inspect': ({ path }) => ({
      path,
      exists: true,
      isWorkspace: true,
      hasFiles: true,
      inside: null,
    }),
    'workspace.open': ({ path }) => opened(path.split('/').at(-1) ?? '', { path }),
    'workspace.tree': () =>
      ({
        collections: [{ id: 'đơn', children: [] }],
        environments: [],
        nodes: { đơn: { id: 'đơn', doc: node, revision: '1', name: 'Đơn' } },
      }) as unknown as Tree,
    'draft.list': () => ({}),
    ...answers,
  });
}

const paths = (engine: ReturnType<typeof computer>) =>
  engine.paramsOf('workspace.open').map(({ path }) => path);
const workspace = () => useSession.getState().workspace?.id;

beforeEach(() => {
  sessionStorage.clear();
  waiting = [];
  useSession.setState({ phase: 'starting', workspace: null, problem: null });
  useOpenedLink.setState({ link: null });
  adoptPlatform({
    ...original,
    arrivals: {
      take: async () => waiting.splice(0),
      listen: (handler) => {
        signal = handler;
      },
    },
  });
});
afterEach(() => adoptPlatform(original));

test('with nothing handed in it reopens the last place', async () => {
  const engine = computer();
  begin(null);
  await vi.waitFor(() => expect(workspace()).toBe('hôm-qua'));
  expect(paths(engine)).toEqual(['/du-an/hôm-qua']);
});

test('opened with a folder it goes straight there, skipping the last workspace', async () => {
  const engine = computer();
  waiting = ['/du-an/cửa-hàng'];
  begin(null);
  await vi.waitFor(() => expect(workspace()).toBe('cửa-hàng'));
  expect(paths(engine)).toEqual(['/du-an/cửa-hàng']);
});

test("opened by a link it goes straight to the link's workspace and then the right place", async () => {
  const engine = computer();
  const link = new URLSearchParams({ workspace: 'cửa-hàng', item: 'đơn' });
  waiting = [`s1post://open?${link}`];
  begin(null);
  await vi.waitFor(() => expect(useOpenedLink.getState().link?.item).toBe('đơn'));
  expect(workspace()).toBe('cửa-hàng');
  expect(paths(engine)).toEqual(['/du-an/cửa-hàng']);
});

test('a link to an unknown workspace still opens the app as usual', async () => {
  computer();
  waiting = ['s1post://open?workspace=la&item=b'];
  begin(null);
  await vi.waitFor(() => expect(workspace()).toBe('hôm-qua'));
  expect(useOpenedLink.getState().link).toBeNull();
});

test('a folder arriving while the app is opening waits until it finishes', async () => {
  let release = () => {};
  const gate = new Promise<void>((done) => {
    release = done;
  });
  const engine = computer({
    'draft.list': async () => {
      await gate;
      return {};
    },
  });
  begin(null);
  await vi.waitFor(() => expect(paths(engine)).toEqual(['/du-an/hôm-qua']));
  waiting = ['/du-an/cửa-hàng'];
  signal();
  release();
  await vi.waitFor(() => expect(workspace()).toBe('cửa-hàng'));
  expect(paths(engine)).toEqual(['/du-an/hôm-qua', '/du-an/cửa-hàng']);
});

test('one that fails to open does not stop the next', async () => {
  computer();
  begin(null);
  await vi.waitFor(() => expect(workspace()).toBe('hôm-qua'));
  waiting = ['s1post://hỏng', '/du-an/cửa-hàng'];
  signal();
  await vi.waitFor(() => expect(workspace()).toBe('cửa-hàng'));
});
