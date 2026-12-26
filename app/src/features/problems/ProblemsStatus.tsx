import { TriangleAlert } from 'lucide-react';
import { t } from '@/i18n';
import { StatusButton } from '@/shell/StatusButton';
import { openTab } from '@/state/tabs';
import { useProblems } from './state';

export const openProblems = (): void => openTab({ type: 'problems', id: 'problems' });

/** Chỉ hiện khi có gì để xem. */
export function ProblemsStatus() {
  const count = useProblems((state) => state.list?.length ?? 0);
  if (!count) return null;
  return (
    <StatusButton icon={TriangleAlert} title={t('Xem vấn đề của workspace')} onClick={openProblems}>
      {t('{count} vấn đề', { count })}
    </StatusButton>
  );
}
