import { create } from 'zustand';
import type { AppSettings } from '@/engine/api';
import { call } from '@/engine/client';
import { setLanguage } from '@/i18n';
import { platform } from '@/platform';
import { onEngine } from './events';

const SAVE_DELAY = 250;
let waiting: ReturnType<typeof setTimeout> | null = null;

/** Có giá trị trước khi giao diện được vẽ lần đầu. */
export const useSettings = create<AppSettings>(() => ({}) as AppSettings);

export async function loadSettings(): Promise<void> {
  apply(await call('settings.get'));
}

export function changeSettings(change: Partial<AppSettings>): void {
  apply({ ...useSettings.getState(), ...change });
  if (waiting) clearTimeout(waiting);
  waiting = setTimeout(() => {
    waiting = null;
    void call('settings.set', { settings: useSettings.getState() });
  }, SAVE_DELAY);
}

/** Người dùng vừa đổi mà chưa kịp lưu thì bản của họ mới hơn bản phần ruột vừa báo. */
onEngine('settingsChanged', () => {
  if (!waiting) void loadSettings();
});
onEngine('resync', () => {
  if (!waiting) void loadSettings();
});

const dark = window.matchMedia?.('(prefers-color-scheme: dark)');

function apply(settings: AppSettings): void {
  setLanguage(settings.language);
  useSettings.setState(settings, true);
  platform.setZoom(settings.zoom / 100);
  paint();
}

function paint(): void {
  const { theme } = useSettings.getState();
  const isDark = theme === 'dark' || (theme === 'system' && dark?.matches);
  document.documentElement.dataset.theme = isDark ? 'dark' : 'light';
}

dark?.addEventListener('change', paint);

export function isDarkTheme(): boolean {
  return document.documentElement.dataset.theme === 'dark';
}
