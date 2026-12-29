import { APP_NAME } from '@/brand/name';
import { t } from '@/i18n';
import { ask } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import type { Platform } from '.';

/** The browser does not reveal a file's real path, so users type it. */
const askPath = (title: string, initial = '') =>
  ask({ title, label: t('Full path'), initial, placeholder: '/Users/…' });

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
    // The new page must not be linked to this one, or it copies the open tab too.
    window.open(`${location.pathname}#${hash}`, '_blank', 'noopener');
  },
  async reveal(path) {
    toast(t('File path'), { description: path });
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
  // The browser handles its own window and menus, and does not wait for the app before closing.
  onClosing: () => {},
  reload: () => location.reload(),
  ready: () => {},
  setTitle(workspace) {
    document.title = workspace ? `${workspace} · ${APP_NAME}` : APP_NAME;
  },
  setTheme: () => {},
  setMenuBar: () => {},
};
