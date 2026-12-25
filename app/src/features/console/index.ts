import { Terminal, Trash2 } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { recall } from '@/state/memory';
import { ConsoleStatus } from './ConsoleStatus';
import { ConsoleView } from './ConsoleView';
import { english } from './english';
import { clearConsole } from './state';

export const console: Feature = {
  id: 'console',
  english,
  drawers: [
    { id: 'console', title: () => 'Console', icon: Terminal, order: 10, component: ConsoleView },
  ],
  status: [
    { id: 'console', title: () => 'Console', side: 'left', order: 10, component: ConsoleStatus },
  ],
  commands: [
    {
      id: 'view.console',
      title: () => t('Mở console'),
      shortcut: 'Mod+Alt+C',
      icon: Terminal,
      menu: ['view', 230],
      run: () => showArea('drawer', recall('drawer', null) === 'console' ? null : 'console'),
    },
    {
      id: 'console.clear',
      title: () => t('Xóa console'),
      icon: Trash2,
      menu: ['view', 235],
      run: clearConsole,
    },
  ],
};
