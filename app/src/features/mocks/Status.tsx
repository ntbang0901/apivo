import { Server } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { StatusButton } from '@/shell/StatusButton';
import { useMocks } from './state';

/** A reminder that a mock is still running, since closing the tab does not stop it. */
export function MockStatus() {
  const count = useMocks(({ running }) => running.length);
  if (!count) return null;
  return (
    <StatusButton
      icon={Server}
      title={t('Show running mocks')}
      onClick={() => showArea('sidebar', 'mocks')}
    >
      {t('{count} {count:mock|mocks} running', { count })}
    </StatusButton>
  );
}
