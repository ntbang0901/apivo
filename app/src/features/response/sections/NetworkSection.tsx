import { HopRow } from '@/features/parts/HopDetails';
import { t } from '@/i18n';
import { useSends } from '@/state/send';
import { EmptyState } from '@/ui/Notice';
import styles from './sections.module.css';

/** Chuyện gì đã xảy ra trên đường truyền, từng lượt đi về một. */
export function NetworkSection({ id }: { id: string }) {
  const hops = useSends((state) => state.reports[id]?.hops);
  if (!hops?.length) return <EmptyState title={t('Chưa có gì được gửi qua mạng')} />;
  return (
    <div className={styles.list}>
      {hops.map((hop, index) => (
        <HopRow key={index} hop={hop} open={index === hops.length - 1} />
      ))}
    </div>
  );
}
