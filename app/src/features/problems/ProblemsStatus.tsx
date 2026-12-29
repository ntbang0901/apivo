import { TriangleAlert } from 'lucide-react';
import { t } from '@/i18n';
import { StatusButton } from '@/shell/StatusButton';
import { openTab } from '@/state/tabs';
import { useProblems } from './state';

export const openProblems = (): void => openTab({ type: 'problems', id: 'problems' });

/** Only shows when there is something to see. */
export function ProblemsStatus() {
  const count = useProblems((state) => state.list?.length ?? 0);
  if (!count) return null;
  return (
    <StatusButton icon={TriangleAlert} title={t('Show workspace problems')} onClick={openProblems}>
      {t('{count} {count:problem|problems}', { count })}
    </StatusButton>
  );
}
