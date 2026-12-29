import { invoke } from '@tauri-apps/api/core';
import { expect, test, vi } from 'vitest';
import { tauriPlatform } from './tauri';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({ listen: vi.fn(), onResized: vi.fn(), isFullscreen: vi.fn() }),
}));
vi.mock('./webMenu', () => ({ keepWebMenuAway: vi.fn() }));

test('the real window opens developer tools for the displayed page', () => {
  tauriPlatform.inspectVisualizer?.();
  expect(invoke).toHaveBeenCalledWith('inspect');
});
