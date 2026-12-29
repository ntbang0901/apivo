import { afterEach, expect, test, vi } from 'vitest';
import { adoptPlatform, platform } from '@/platform';
import { opened } from '../../tests/workspaces';
import { useSession } from './session';
import './title';

const original = { ...platform };
afterEach(() => adoptPlatform(original));

test('the window carries the workspace name, to tell it apart in the window list', () => {
  const setTitle = vi.fn();
  adoptPlatform({ ...original, setTitle });
  useSession.setState({ workspace: opened('a', { name: 'Cửa hàng' }) });
  useSession.setState({ workspace: opened('a', { name: 'Cửa hàng', description: 'mới' }) });
  useSession.setState({ workspace: opened('a', { name: 'Kho' }) });
  useSession.setState({ workspace: null });
  expect(setTitle.mock.calls).toEqual([['Cửa hàng'], ['Kho'], [null]]);
});
