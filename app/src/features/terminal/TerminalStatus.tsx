import { t } from '@/i18n';
import { showArea, useDrawer } from '@/shell/areas';
import { StatusButton } from '@/shell/StatusButton';
import { useShortcut } from '@/shell/shortcuts';
import { toggleTerminal } from './show';

export function TerminalStatus() {
  const [drawer] = useDrawer();
  const isOpen = drawer === 'terminal';
  return (
    <StatusButton
      title={isOpen ? t('Close terminal') : t('Open terminal')}
      shortcut={useShortcut('view.terminal')}
      active={isOpen}
      onClick={() => (isOpen ? showArea('drawer', null) : void toggleTerminal())}
    >
      Terminal
    </StatusButton>
  );
}
