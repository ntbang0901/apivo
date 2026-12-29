import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import type { Api } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../tests/engine';
import { appSettings } from '../../tests/world';
import { openPath, startAt } from './opening';
import { useSession } from './session';

type Seen = Omit<Api['workspace.inspect']['result'], 'path'>;
const seen: Seen = { exists: true, isWorkspace: false, hasFiles: false, inside: null };

function folder(change: Partial<Seen>) {
  return fakeEngine({
    'workspace.inspect': ({ path }) => ({ path, ...seen, ...change }),
    'workspace.open': ({ path }) => ({ id: path, path, name: path }) as never,
    'workspace.create': ({ path, name }) => ({ id: path, path, name }) as never,
    'workspace.tree': () => ({ collections: [], environments: [], mocks: [], nodes: {} }),
    'state.all': () => ({ app: {}, workspace: {} }),
    'draft.list': () => ({}),
    'workspace.list': () => [],
    'settings.get': () => appSettings(),
  });
}

const path = '/du-an/cửa hàng';

beforeEach(() => {
  sessionStorage.clear();
  useSession.setState({ phase: 'welcome', workspace: null, problem: null });
});

test('a folder already a workspace opens at once', async () => {
  folder({ isWorkspace: true });
  expect(await openPath(path)).toBe(true);
  expect(useSession.getState().workspace?.path).toBe(path);
});

test('a subfolder of a workspace opens that workspace', async () => {
  folder({ inside: '/du-an' });
  expect(await openPath(path)).toBe(true);
  expect(useSession.getState().workspace?.path).toBe('/du-an');
});

test('not a workspace yet, it asks, and only creates when the user agrees', async () => {
  const engine = folder({ hasFiles: true });
  render(<DialogHost />);
  const refused = openPath(path);
  await screen.findByText(/touches nothing else/);
  await userEvent.keyboard('{Escape}');
  expect(await refused).toBe(false);
  expect(engine.paramsOf('workspace.create')).toEqual([]);

  const agreed = openPath(path);
  await userEvent.click(await screen.findByRole('button', { name: 'Create workspace' }));
  expect(await agreed).toBe(true);
  expect(engine.paramsOf('workspace.create')).toEqual([{ path, name: 'cửa hàng' }]);
});

test('an app opened at a folder that is not a workspace asks, without reporting an error', async () => {
  const engine = folder({ hasFiles: true });
  render(<DialogHost />);
  void startAt(path);
  await userEvent.click(await screen.findByRole('button', { name: 'Create workspace' }));
  await vi.waitFor(() => expect(useSession.getState().workspace?.path).toBe(path));
  expect(useSession.getState().problem).toBeNull();
  expect(engine.paramsOf('workspace.open')).toEqual([]);
});

test('a missing folder creates nothing', async () => {
  const engine = folder({ exists: false });
  expect(await openPath(path)).toBe(false);
  expect(engine.paramsOf('workspace.create')).toEqual([]);
});
