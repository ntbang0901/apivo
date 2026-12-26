import { invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { readText, writeText } from '@tauri-apps/plugin-clipboard-manager';
import { open, save } from '@tauri-apps/plugin-dialog';
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from '@tauri-apps/plugin-notification';
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener';
import type { Platform } from '.';
import { showMenuBar } from './tauriMenu';

const from = (start: string | undefined) => (start ? { defaultPath: start } : {});
const onMac = /Mac/.test(navigator.platform);

/** Toàn màn hình thì macOS giấu nút đóng cửa sổ, nên thanh tiêu đề không phải chừa chỗ nữa. */
async function markFullscreen(): Promise<void> {
  const isFull = await getCurrentWindow().isFullscreen();
  document.documentElement.toggleAttribute('data-fullscreen', isFull);
}
if (onMac) void getCurrentWindow().onResized(() => void markFullscreen());

export const tauriPlatform: Platform = {
  hasTrafficLights: onMac,
  pickFolder: ({ title, start }) =>
    open({ title, directory: true, canCreateDirectories: true, ...from(start) }),
  async pickFiles({ title, start, many = false, types = [] }) {
    const picked = await open({ title, multiple: many, filters: types, ...from(start) });
    return picked === null ? [] : [picked].flat();
  },
  pickSavePath: ({ title, start, name }) =>
    save({ title, canCreateDirectories: true, defaultPath: start ? `${start}/${name}` : name }),
  openExternal: (url) => openUrl(url),
  reveal: (path) => revealItemInDir(path),
  copy: (text) => writeText(text),
  // Bộ nhớ tạm đang giữ ảnh hay file thì không có chữ nào để dán.
  paste: () => readText().catch(() => ''),
  setZoom: (scale) => void getCurrentWebview().setZoom(scale),
  async notify(title, body) {
    const allowed = (await isPermissionGranted()) || (await requestPermission()) === 'granted';
    if (allowed) sendNotification({ title, body });
  },
  // Tauri giữ cửa sổ lại cho tới khi hàm này chạy xong rồi mới đóng.
  onClosing: (save) => void getCurrentWindow().onCloseRequested(save),
  quit: () => void getCurrentWindow().close(),
  ready: () => void invoke('ready'),
  setTheme: (theme) => void getCurrentWindow().setTheme(theme === 'system' ? null : theme),
  setMenuBar: (menus) => {
    if (onMac) showMenuBar(menus);
  },
};
