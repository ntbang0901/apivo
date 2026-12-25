import { Pairs } from '@/features/parts/Pairs';
import { t } from '@/i18n';
import { useSends } from '@/state/send';
import { EmptyState } from '@/ui/Notice';
import styles from './sections.module.css';

export function HeadersSection({ id }: { id: string }) {
  const response = useSends((state) => state.reports[id]?.response);
  if (!response) return <EmptyState title={t('Không có response nên không có header')} />;
  return (
    <div className={styles.page}>
      <Pairs pairs={response.headers} />
      {response.trailers.length > 0 && (
        <Pairs title={t('Trailer, đến sau body')} pairs={response.trailers} />
      )}
    </div>
  );
}
