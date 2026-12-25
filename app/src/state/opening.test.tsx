import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { Api } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../tests/engine';
import { openPath } from './opening';
import { useSession } from './session';

type Seen = Omit<Api['workspace.inspect']['result'], 'path'>;
const seen: Seen = { exists: true, isWorkspace: false, hasFiles: false, inside: null };

function folder(change: Partial<Seen>) {
  return fakeEngine({
    'workspace.inspect': ({ path }) => ({ path, ...seen, ...change }),
    'workspace.open': ({ path }) => ({ id: path, path, name: path }) as never,
    'workspace.create': ({ path, name }) => ({ id: path, path, name }) as never,
    'workspace.tree': () => ({ collections: [], environments: [], nodes: {} }),
    'state.all': () => ({ app: {}, workspace: {} }),
    'draft.list': () => ({}),
    'workspace.list': () => [],
  });
}

const path = '/du-an/cửa hàng';

beforeEach(() => useSession.setState({ phase: 'welcome', workspace: null }));

test('thư mục đã là workspace thì mở luôn', async () => {
  folder({ isWorkspace: true });
  expect(await openPath(path)).toBe(true);
  expect(useSession.getState().workspace?.path).toBe(path);
});

test('thư mục con của một workspace thì mở chính workspace đó', async () => {
  folder({ inside: '/du-an' });
  expect(await openPath(path)).toBe(true);
  expect(useSession.getState().workspace?.path).toBe('/du-an');
});

test('chưa phải workspace thì hỏi, và chỉ tạo khi người dùng đồng ý', async () => {
  const engine = folder({ hasFiles: true });
  render(<DialogHost />);
  const refused = openPath(path);
  await screen.findByText(/không đụng tới file nào khác/);
  await userEvent.keyboard('{Escape}');
  expect(await refused).toBe(false);
  expect(engine.paramsOf('workspace.create')).toEqual([]);

  const agreed = openPath(path);
  await userEvent.click(await screen.findByRole('button', { name: 'Tạo workspace' }));
  expect(await agreed).toBe(true);
  expect(engine.paramsOf('workspace.create')).toEqual([{ path, name: 'cửa hàng' }]);
});

test('thư mục không có thì không tạo gì', async () => {
  const engine = folder({ exists: false });
  expect(await openPath(path)).toBe(false);
  expect(engine.paramsOf('workspace.create')).toEqual([]);
});
