import { Server } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { StatusButton } from '@/shell/StatusButton';
import { useMocks } from './state';

/** Nhắc rằng còn mock đang chạy, vì đóng tab không dừng mock. */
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
