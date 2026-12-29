import { Plus, SquareTerminal } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { onMac } from '@/shell/shortcuts';
import { newTerminal, toggleTerminal } from './show';
import { TerminalStatus } from './TerminalStatus';
import { TerminalView } from './TerminalView';
import { vietnamese } from './vietnamese';

export const terminal: Feature = {
  id: 'terminal',
  vietnamese,
  drawers: [
    {
      id: 'terminal',
      title: () => 'Terminal',
      icon: SquareTerminal,
      order: 20,
      component: TerminalView,
    },
  ],
  status: [
    { id: 'terminal', title: () => 'Terminal', side: 'left', order: 5, component: TerminalStatus },
  ],
  commands: [
    {
      id: 'view.terminal',
      title: () => t('Open terminal'),
      // macOS uses ⌘ with this key to switch windows.
      shortcut: onMac ? 'Ctrl+`' : 'Mod+`',
      icon: SquareTerminal,
      menu: ['view', 240],
      run: toggleTerminal,
    },
    {
      id: 'terminal.new',
      title: () => t('New terminal'),
      shortcut: onMac ? 'Ctrl+Shift+`' : 'Mod+Shift+`',
      icon: Plus,
      menu: ['view', 245],
      run: newTerminal,
    },
  ],
};
