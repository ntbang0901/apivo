import { APP_NAME } from '@/brand/name';
import { t } from '@/i18n';
import { ask } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import type { Platform } from '.';

/** Trình duyệt không cho biết đường dẫn thật của file, nên người dùng tự gõ. */
const askPath = (title: string, initial = '') =>
  ask({ title, label: t('Đường dẫn đầy đủ'), initial, placeholder: '/Users/…' });

export const browserPlatform: Platform = {
  hasTrafficLights: false,
  hasSystemDialogs: false,
  pickFolder: ({ title, start }) => askPath(title, start),
  async pickFiles({ title, start }) {
    const path = await askPath(title, start);
    return path ? [path] : [];
  },
  pickSavePath: ({ title, start, name }) => askPath(title, start ? `${start}/${name}` : name),
  async openExternal(url) {
    window.open(url, '_blank', 'noopener,noreferrer');
  },
  async openWindow(path) {
    const token = sessionStorage.getItem('token') ?? '';
    const hash = new URLSearchParams({ token, workspace: path });
    // Trang mới không được nối với trang này, nếu không nó chép luôn cả tab đang mở.
    window.open(`${location.pathname}#${hash}`, '_blank', 'noopener');
  },
  async reveal(path) {
    toast(t('Đường dẫn của file'), { description: path });
  },
  copy: (text) => navigator.clipboard.writeText(text),
  paste: () => navigator.clipboard.readText(),
  setZoom(scale) {
    const { style } = document.documentElement;
    style.setProperty('zoom', String(scale));
    style.setProperty('--page-zoom', String(scale));
  },
  async notify(title, body) {
    toast(title, { description: body });
  },
  // Trình duyệt tự lo cửa sổ và menu của nó, và không đợi app làm gì trước khi đóng.
  onClosing: () => {},
  reload: () => location.reload(),
  ready: () => {},
  setTitle(workspace) {
    document.title = workspace ? `${workspace} · ${APP_NAME}` : APP_NAME;
  },
  setTheme: () => {},
  setMenuBar: () => {},
};
