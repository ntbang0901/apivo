import { useEffect } from 'react';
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

const useDefaults = create<{ defaults: AppSettings | null }>(() => ({ defaults: null }));

/** Cài đặt lúc vừa cài app, để biết mục nào người dùng đã đổi. `null` khi chưa đọc xong. */
export function useDefaultSettings(): AppSettings | null {
  const { defaults } = useDefaults();
  useEffect(() => {
    if (defaults) return;
    // Không biết mặc định thì chỉ thiếu dấu đã đổi, các cài đặt vẫn chỉnh được.
    call('settings.defaults').then(
      (defaults) => useDefaults.setState({ defaults }),
      () => {},
    );
  }, [defaults]);
  return defaults;
}

/** Số lần người dùng đã đổi, để biết bản đang đọc dở có còn mới không. */
let changes = 0;

export async function loadSettings(): Promise<void> {
  const before = changes;
  const settings = await call('settings.get');
  // Đổi trong lúc đang đọc thì bản của họ mới hơn. Ghi xong phần ruột sẽ báo và đọc lại.
  if (changes === before) apply(settings);
}

export function changeSettings(change: Partial<AppSettings>): void {
  changes++;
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
