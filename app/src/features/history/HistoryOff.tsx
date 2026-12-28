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
      title={t('History is off')}
      actions={<Button onClick={startRecording}>{t('Turn on history')}</Button>}
    >
      {t('Turn it on to keep every send on this machine, ready to review and send again.')}
    </EmptyState>
  );
}
