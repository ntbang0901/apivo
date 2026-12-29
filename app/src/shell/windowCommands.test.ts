import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { adoptPlatform, platform } from '@/platform';
import { useSession } from '@/state/session';
import { fakeEngine } from '../../tests/engine';
import { opened } from '../../tests/workspaces';
import { shell } from './feature';
import { isUsable, register, runCommand } from './registry';

const original = { ...platform };
const command = (id: string) => {
  const found = shell.commands?.find((one) => one.id === id);
  if (!found) throw new Error(`không có lệnh ${id}`);
  return found;
};

register(shell);
beforeEach(() => {
  fakeEngine();
  useSession.setState({ phase: 'open', workspace: opened('a') });
});
afterEach(() => adoptPlatform(original));

test('a new window opens the same workspace', async () => {
  const openWindow = vi.fn(async () => {});
  adoptPlatform({ ...original, openWindow });
  await runCommand('window.new');
  await vi.waitFor(() => expect(openWindow).toHaveBeenCalledWith('/du-an/a'));
});

test('with no workspace open there is nothing to open again', () => {
  adoptPlatform({ ...original, openWindow: async () => {} });
  expect(isUsable(command('window.new'))).toBe(true);
  useSession.setState({ phase: 'welcome', workspace: null });
  expect(isUsable(command('window.new'))).toBe(false);
});

test('closing the window exists only where the app owns its window', () => {
  expect(isUsable(command('window.close'))).toBe(false);
  adoptPlatform({ ...original, closeWindow: () => {} });
  expect(isUsable(command('window.close'))).toBe(true);
  useSession.setState({ phase: 'welcome', workspace: null });
  expect(isUsable(command('window.close'))).toBe(true);
});
