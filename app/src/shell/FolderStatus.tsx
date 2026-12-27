import { FolderOpen } from 'lucide-react';
import { t } from '@/i18n';
import { runCommand } from './registry';
import { StatusButton } from './StatusButton';
import { useShortcut } from './shortcuts';

export function FolderStatus() {
  return (
    <StatusButton
      icon={FolderOpen}
      title={t('Mở thư mục')}
      shortcut={useShortcut('workspace.open')}
      onClick={() => runCommand('workspace.open')}
    >
      {t('Mở thư mục')}
    </StatusButton>
  );
}
