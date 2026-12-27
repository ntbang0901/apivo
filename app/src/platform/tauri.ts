import { Channel, invoke } from '@tauri-apps/api/core';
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
import { APP_NAME } from '@/brand/name';
import type { MenuBarMenu, Platform } from '.';
import { keepWebMenuAway } from './webMenu';

const from = (start: string | undefined) => (start ? { defaultPath: start } : {});
const onMac = /Mac/.test(navigator.platform);

/** Toàn màn hình thì macOS giấu nút đóng cửa sổ, nên thanh tiêu đề không phải chừa chỗ nữa. */
async function markFullscreen(): Promise<void> {
  const isFull = await getCurrentWindow().isFullscreen();
  document.documentElement.toggleAttribute('data-fullscreen', isFull);
}
if (onMac) void getCurrentWindow().onResized(() => void markFullscreen());
keepWebMenuAway();

/** Việc của từng mục trên thanh menu, theo ID. Menu đổi nhiều lần nhưng chỉ có một chỗ nghe. */
let actions = new Map<string, () => void>();
void getCurrentWindow().listen<string>('menu', ({ payload }) => actions.get(payload)?.());

function showMenuBar(menus: MenuBarMenu[]): void {
  actions = new Map(
    menus
      .flatMap(({ entries }) => entries)
      .flatMap((entry) =>
        typeof entry === 'object' && 'run' in entry ? [[entry.id, entry.run]] : [],
      ),
  );
  void invoke('set_menu_bar', { menus });
}

export const tauriPlatform: Platform = {
  hasTrafficLights: onMac,
  hasSystemDialogs: true,
  pickFolder: ({ title, start }) =>
    open({ title, directory: true, canCreateDirectories: true, ...from(start) }),
  async pickFiles({ title, start, many = false, types = [] }) {
    const picked = await open({ title, multiple: many, filters: types, ...from(start) });
    return picked === null ? [] : [picked].flat();
  },
  pickSavePath: ({ title, start, name }) =>
    save({ title, canCreateDirectories: true, defaultPath: start ? `${start}/${name}` : name }),
  openExternal: (url) => openUrl(url),
  openWindow: (path) => invoke('open_window', { path }),
  closeWindow: () => void getCurrentWindow().close(),
  arrivals: {
    take: () => invoke('take_arrivals'),
    listen: (handler) => void getCurrentWindow().listen('arrived', handler),
  },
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
  reload: () => location.reload(),
  inspect: () => void invoke('inspect'),
  // Công cụ của WebKit mở cho cả cửa sổ, và xem được từng khung, kể cả khung cách ly.
  inspectVisualizer: () => void invoke('inspect'),
  updates: {
    check: () => invoke('check_update'),
    install: (onProgress) => invoke('install_update', { progress: new Channel(onProgress) }),
    restart: () => invoke('restart_to_update'),
  },
  ready: () => void invoke('ready'),
  appear: () => void invoke('appear'),
  setTitle: (workspace) => void getCurrentWindow().setTitle(workspace ?? APP_NAME),
  setTheme: (theme) => void getCurrentWindow().setTheme(theme === 'system' ? null : theme),
  setMenuBar: (menus) => {
    if (onMac) showMenuBar(menus);
  },
};
