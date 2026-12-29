import { t } from '@/i18n';
import { toggleView, useDrawer } from '@/shell/areas';
import { StatusButton } from '@/shell/StatusButton';
import { useShortcut } from '@/shell/shortcuts';
import { isError } from './entries';
import { useConsole } from './state';

/** The button that opens the console, with the error count so problems are noticed without opening it. */
export function ConsoleStatus() {
  const [drawer] = useDrawer();
  const errors = useConsole((state) => state.entries.filter(isError).length);
  const open = drawer === 'console';
  return (
    <StatusButton
      title={open ? t('Close console') : t('Open console')}
      shortcut={useShortcut('view.console')}
      active={open}
      onClick={() => toggleView('drawer', 'console')}
    >
      Console
      {errors > 0 && <strong>{t('{count} {count:error|errors}', { count: errors })}</strong>}
    </StatusButton>
  );
}
