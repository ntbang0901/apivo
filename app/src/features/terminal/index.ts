import { Plus, SquareTerminal } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { onMac } from '@/shell/shortcuts';
import { english } from './english';
import { newTerminal, toggleTerminal } from './show';
import { TerminalStatus } from './TerminalStatus';
import { TerminalView } from './TerminalView';

export const terminal: Feature = {
  id: 'terminal',
  english,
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
    { id: 'terminal', title: () => 'Terminal', side: 'left', order: 20, component: TerminalStatus },
  ],
  commands: [
    {
      id: 'view.terminal',
      title: () => t('Mở terminal'),
      // macOS dùng ⌘ kèm phím này để đổi cửa sổ.
      shortcut: onMac ? 'Ctrl+`' : 'Mod+`',
      icon: SquareTerminal,
      menu: ['view', 240],
      run: toggleTerminal,
    },
    {
      id: 'terminal.new',
      title: () => t('Terminal mới'),
      shortcut: onMac ? 'Ctrl+Shift+`' : 'Mod+Shift+`',
      icon: Plus,
      menu: ['view', 245],
      run: newTerminal,
    },
  ],
};
