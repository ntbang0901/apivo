import { Logs, Trash2 } from 'lucide-react';
import { t } from '@/i18n';
import { toggleView } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { ConsoleStatus } from './ConsoleStatus';
import { ConsoleView } from './ConsoleView';
import { clearConsole } from './state';
import { vietnamese } from './vietnamese';

export const console: Feature = {
  id: 'console',
  vietnamese,
  drawers: [
    { id: 'console', title: () => 'Console', icon: Logs, order: 10, component: ConsoleView },
  ],
  status: [
    { id: 'console', title: () => 'Console', side: 'left', order: 10, component: ConsoleStatus },
  ],
  commands: [
    {
      id: 'view.console',
      title: () => t('Open console'),
      shortcut: 'Mod+Alt+J',
      icon: Logs,
      menu: ['view', 230],
      run: () => toggleView('drawer', 'console'),
    },
    {
      id: 'console.clear',
      title: () => t('Clear console'),
      shortcut: 'Mod+Alt+K',
      icon: Trash2,
      menu: ['view', 235],
      run: clearConsole,
    },
  ],
};
