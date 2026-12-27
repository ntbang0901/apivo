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
  {
    id: 'window.reload',
    title: () => t('Tải lại cửa sổ'),
    icon: RefreshCw,
    anywhere: true,
    menu: ['view', 500],
    run: reloadWindow,
  },
  {
    id: 'window.inspect',
    title: () => t('Công cụ cho nhà phát triển'),
    icon: SearchCode,
    anywhere: true,
    enabled: () => platform.inspect !== undefined,
    menu: ['view', 510],
    run: () => platform.inspect?.(),
  },
  {
    id: 'app.log',
    title: () => t('Hiện nhật ký của app'),
    icon: FileClock,
    anywhere: true,
    menu: ['help', 200],
    run: showLog,
  },
  {
    id: 'app.diagnostics',
    title: () => t('Sao chép thông tin chẩn đoán'),
    icon: ClipboardCopy,
    anywhere: true,
    menu: ['help', 210],
    run: copyDiagnostics,
  },
];
