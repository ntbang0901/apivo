import { useEffect } from 'react';
import { create } from 'zustand';
import type { AppSettings } from '@/engine/api';
import { call } from '@/engine/client';
import { setLanguage } from '@/i18n';
import { platform } from '@/platform';
import { onEngine } from './events';
import { writeLater } from './later';
import { changedFields, gather, type Patch, patched, settle } from './settingsPatch';
import { applyTheme } from './theme';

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

/** Fields the user changed that the engine has not accepted yet. */
const unsent: Patch = {};

/** Có tin cài đặt vừa đổi tới trong lúc `unsent` còn che một phần bản đọc về. */
let isBehind = false;

/** Mỗi lượt đang đọc gom những mục người dùng đổi mà bản đọc về có thể chưa có. */
const reading = new Set<Patch>();

export async function loadSettings(): Promise<void> {
  const since: Patch = { ...unsent };
  reading.add(since);
  try {
    apply(patched(await call('settings.get'), since));
  } finally {
    reading.delete(since);
  }
}

export function changeSettings(change: Partial<AppSettings>): void {
  const now = useSettings.getState();
  const fields = changedFields(now as unknown as Patch, change);
  gather(unsent, fields);
  for (const since of reading) gather(since, fields);
  apply(patched(now, fields));
  writeLater(KEY, SAVE_DELAY, send);
}

/** Send only the changed fields: the copy held here may be older than what another window wrote. */
async function send(): Promise<void> {
  const change = { ...unsent };
  if (!Object.keys(change).length) return;
  await call('settings.change', { change: change as Partial<AppSettings> });
  // A field changed again while it was being sent still has to be sent.
  settle(unsent, change);
  // Cửa sổ khác có thể đã ghi đè đúng mục này, không đọc lại thì hai cửa sổ khác nhau mãi.
  if (!isBehind || Object.keys(unsent).length) return;
  isBehind = false;
  void loadSettings();
}

function follow(): void {
  if (Object.keys(unsent).length) isBehind = true;
  void loadSettings();
}
onEngine('settingsChanged', follow);
onEngine('resync', follow);

function apply(settings: AppSettings): void {
  setLanguage(settings.language);
  useSettings.setState(settings, true);
  const zoom = settings.zoom / 100;
  platform.setZoom(zoom);
  // Cho những chỗ phải khớp với thứ không phóng to theo, như nút đóng cửa sổ của macOS.
  document.documentElement.style.setProperty('--zoom', String(zoom));
  applyTheme(settings);
}
