import { useEffect } from 'react';
import { create } from 'zustand';
import type { AppSettings } from '@/engine/api';
import { call } from '@/engine/client';
import { setLanguage } from '@/i18n';
import { platform } from '@/platform';
import { onEngine } from './events';
import { writeLater } from './later';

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

/** Những mục người dùng đã đổi mà phần ruột chưa nhận. */
const unsent: Partial<AppSettings> = {};

/** Mỗi lượt đang đọc gom những mục người dùng đổi mà bản đọc về có thể chưa có. */
const reading = new Set<Partial<AppSettings>>();

export async function loadSettings(): Promise<void> {
  const since: Partial<AppSettings> = { ...unsent };
  reading.add(since);
  try {
    apply({ ...(await call('settings.get')), ...since });
  } finally {
    reading.delete(since);
  }
}

export function changeSettings(change: Partial<AppSettings>): void {
  Object.assign(unsent, change);
  for (const since of reading) Object.assign(since, change);
  apply({ ...useSettings.getState(), ...change });
  writeLater(KEY, SAVE_DELAY, send);
}

/** Chỉ gửi mục đã đổi, không gửi cả bộ: bộ đang giữ có thể cũ hơn thứ cửa sổ khác vừa ghi. */
async function send(): Promise<void> {
  const change = { ...unsent };
  await call('settings.change', { change });
  // Mục bị đổi tiếp trong lúc đang gửi thì còn phải gửi nữa.
  for (const key of Object.keys(change) as (keyof AppSettings)[]) {
    if (unsent[key] === change[key]) delete unsent[key];
  }
}

const follow = (): void => void loadSettings();
onEngine('settingsChanged', follow);
onEngine('resync', follow);

const dark = window.matchMedia?.('(prefers-color-scheme: dark)');

function apply(settings: AppSettings): void {
  // Cho `public/boot.js` tô đúng nền ở lần mở sau, trước khi đọc được cài đặt.
  localStorage.setItem('theme', settings.theme);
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
