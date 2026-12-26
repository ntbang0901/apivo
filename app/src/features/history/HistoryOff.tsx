import { History } from 'lucide-react';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';

export const useIsRecording = (): boolean => useSettings(({ history }) => history.enabled);

export function startRecording(): void {
  const { history } = useSettings.getState();
  changeSettings({ history: { ...history, enabled: true } });
}

export function HistoryOff() {
  return (
    <EmptyState
      icon={History}
      title={t('Lịch sử đang tắt')}
      actions={<Button onClick={startRecording}>{t('Bật lịch sử')}</Button>}
    >
      {t('Bật lên thì mỗi lần gửi được giữ lại trên máy này, để xem và gửi lại khi cần.')}
    </EmptyState>
  );
}
