import { AppWindow, ClipboardCopy, FileClock, RefreshCw, SearchCode } from 'lucide-react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { reloadWindow } from '@/state/leaving';
import { copyDiagnostics, showLog } from '@/state/mishaps';
import { useSession } from '@/state/session';
import type { Command } from './registry';
import { openApart } from './workspaceActions';

export const windowCommands: Command[] = [
  {
    id: 'window.new',
    title: () => t('New window'),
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
    title: () => t('Close window'),
    shortcut: 'Mod+Shift+W',
    anywhere: true,
    enabled: () => platform.closeWindow !== undefined,
    menu: ['file', 430],
    run: () => platform.closeWindow?.(),
  },
  {
    id: 'window.reload',
    title: () => t('Reload window'),
    icon: RefreshCw,
    anywhere: true,
    menu: ['view', 500],
    run: reloadWindow,
  },
  {
    id: 'window.inspect',
    title: () => t('Developer tools'),
    icon: SearchCode,
    anywhere: true,
    enabled: () => platform.inspect !== undefined,
    menu: ['view', 510],
    run: () => platform.inspect?.(),
  },
  {
    id: 'app.log',
    title: () => t('Show app log'),
    icon: FileClock,
    anywhere: true,
    menu: ['help', 200],
    run: showLog,
  },
  {
    id: 'app.diagnostics',
    title: () => t('Copy diagnostics'),
    icon: ClipboardCopy,
    anywhere: true,
    menu: ['help', 210],
    run: copyDiagnostics,
  },
];
