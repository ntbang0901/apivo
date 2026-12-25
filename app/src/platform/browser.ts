import { t } from '@/i18n';
import { ask } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import type { Platform } from '.';

/** Trình duyệt không cho biết đường dẫn thật của file, nên người dùng tự gõ. */
const askPath = (title: string, initial = '') =>
  ask({ title, label: t('Đường dẫn đầy đủ'), initial, placeholder: '/Users/…' });

export const browserPlatform: Platform = {
  hasTrafficLights: false,
  pickFolder: ({ title, start }) => askPath(title, start),
  async pickFiles({ title, start }) {
    const path = await askPath(title, start);
    return path ? [path] : [];
  },
  pickSavePath: ({ title, start, name }) => askPath(title, start ? `${start}/${name}` : name),
  async openExternal(url) {
    window.open(url, '_blank', 'noopener,noreferrer');
  },
  async reveal(path) {
    toast(t('Đường dẫn của file'), { description: path });
  },
  copy: (text) => navigator.clipboard.writeText(text),
  setZoom: (scale) => document.documentElement.style.setProperty('zoom', String(scale)),
  async notify(title, body) {
    toast(title, { description: body });
  },
  onClosing: (save) => window.addEventListener('pagehide', () => void save()),
  // Trình duyệt tự lo cửa sổ và menu của nó.
  quit: () => {},
  ready: () => {},
  setTheme: () => {},
  setMenuBar: () => {},
};
