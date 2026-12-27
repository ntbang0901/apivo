import { useEffect } from 'react';
import { t } from '@/i18n';
import { useSends } from '@/state/send';
import { useSettings } from '@/state/settings';
import { toast } from '@/ui/toast';
import { changeIntro } from '../state';
import { startTour } from './state';

/** Người mới vừa thấy response đầu tiên thì mời dạo một vòng, một lần duy nhất. */
export function useTourInvite(): void {
  const isDue = useSettings((settings) => settings.intro?.tourDue === true);
  useEffect(() => {
    if (!isDue) return;
    const invite = ({ reports }: ReturnType<typeof useSends.getState>) => {
      if (!Object.values(reports).some(({ response }) => response)) return;
      stop();
      changeIntro({ tourDue: false });
      toast(t('Đã có response đầu tiên. Dạo một vòng quanh app chứ?'), {
        kind: 'ok',
        action: { label: t('Dạo một vòng'), run: () => void startTour() },
        timeout: 20_000,
      });
    };
    const stop = useSends.subscribe(invite);
    invite(useSends.getState());
    return stop;
  }, [isDue]);
}
