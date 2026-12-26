import { AppWindow } from 'lucide-react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import type { Command } from './registry';
import { openApart } from './workspaceActions';

export const windowCommands: Command[] = [
  {
    id: 'window.new',
    title: () => t('Cửa sổ mới'),
    shortcut: 'Mod+Shift+N',
    icon: AppWindow,
    enabled: () => platform.openWindow !== undefined,
    menu: ['file', 180],
    run: () => {
      const { workspace } = useSession.getState();
      if (workspace) return openApart(workspace.path);
    },
  },
  {
    id: 'window.close',
    title: () => t('Đóng cửa sổ'),
    shortcut: 'Mod+Shift+W',
    anywhere: true,
    enabled: () => platform.closeWindow !== undefined,
    menu: ['file', 430],
    run: () => platform.closeWindow?.(),
  },
];
