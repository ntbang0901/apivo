import { HopRow } from '@/features/parts/HopDetails';
import { t } from '@/i18n';
import { useHeldScroll } from '@/state/held';
import { useSends } from '@/state/send';
import { EmptyState } from '@/ui/Notice';
import styles from './sections.module.css';

/** Chuyện gì đã xảy ra trên đường truyền, từng lượt đi về một. */
export function NetworkSection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const scroll = useHeldScroll(`network ${id}`);
  if (!report?.hops.length) return <EmptyState title={t('Nothing was sent over the network')} />;
  const { hops, response } = report;
  return (
    <div ref={scroll} className={styles.list}>
      {hops.map((hop, index) => (
        <HopRow
          key={index}
          name={`${id} ${index}`}
          hop={hop}
          open={index === hops.length - 1}
          // Response không trọn vẹn thì mục body không có gì để xem.
          withReceivedBody={!response}
        />
      ))}
    </div>
  );
}
