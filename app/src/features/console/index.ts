import { Logs, Trash2 } from 'lucide-react';
import { t } from '@/i18n';
import { toggleView } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { ConsoleStatus } from './ConsoleStatus';
import { ConsoleView } from './ConsoleView';
import { english } from './english';
import { clearConsole } from './state';

export const console: Feature = {
  id: 'console',
  english,
  drawers: [
    { id: 'console', title: () => 'Console', icon: Logs, order: 10, component: ConsoleView },
  ],
  status: [
    { id: 'console', title: () => 'Console', side: 'left', order: 10, component: ConsoleStatus },
  ],
  commands: [
    {
      id: 'view.console',
      title: () => t('Mở console'),
      shortcut: 'Mod+Alt+J',
      icon: Logs,
      menu: ['view', 230],
      run: () => toggleView('drawer', 'console'),
    },
    {
      id: 'console.clear',
      title: () => t('Xóa console'),
      shortcut: 'Mod+Alt+K',
      icon: Trash2,
      menu: ['view', 235],
      run: clearConsole,
    },
  ],
};
