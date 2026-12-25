import { create } from 'zustand';
import type { AppSettings } from '@/engine/api';
import { call } from '@/engine/client';
import { setLanguage } from '@/i18n';
import { platform } from '@/platform';
import { onEngine } from './events';
import { isWaiting, writeLater } from './later';

const SAVE_DELAY = 250;
const KEY = 'settings';

/** Có giá trị trước khi giao diện được vẽ lần đầu. */
export const useSettings = create<AppSettings>(() => ({}) as AppSettings);

export async function loadSettings(): Promise<void> {
  apply(await call('settings.get'));
}

export function changeSettings(change: Partial<AppSettings>): void {
  apply({ ...useSettings.getState(), ...change });
  writeLater(KEY, SAVE_DELAY, () => call('settings.set', { settings: useSettings.getState() }));
}

/** Người dùng vừa đổi mà chưa kịp lưu thì bản của họ mới hơn bản phần ruột vừa báo. */
function follow(): void {
  if (!isWaiting(KEY)) void loadSettings();
}
onEngine('settingsChanged', follow);
onEngine('resync', follow);

const dark = window.matchMedia?.('(prefers-color-scheme: dark)');

function apply(settings: AppSettings): void {
  setLanguage(settings.language);
  useSettings.setState(settings, true);
  const zoom = settings.zoom / 100;
  platform.setZoom(zoom);
  // Cho những chỗ phải khớp với thứ không phóng to theo, như nút đóng cửa sổ của macOS.
  document.documentElement.style.setProperty('--zoom', String(zoom));
  platform.setTheme(settings.theme);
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
