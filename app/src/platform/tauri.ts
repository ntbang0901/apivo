import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { open, save } from '@tauri-apps/plugin-dialog';
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from '@tauri-apps/plugin-notification';
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener';
import type { Platform } from '.';

const from = (start: string | undefined) => (start ? { defaultPath: start } : {});

export const tauriPlatform: Platform = {
  hasTrafficLights: /Mac/.test(navigator.platform),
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
  setZoom: (scale) => void getCurrentWebview().setZoom(scale),
  async notify(title, body) {
    const allowed = (await isPermissionGranted()) || (await requestPermission()) === 'granted';
    if (allowed) sendNotification({ title, body });
  },
  // Tauri giữ cửa sổ lại cho tới khi hàm này chạy xong rồi mới đóng.
  onClosing: (save) => void getCurrentWindow().onCloseRequested(save),
};
