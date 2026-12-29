import { HopRow } from '@/features/parts/HopDetails';
import { t } from '@/i18n';
import { useHeldScroll } from '@/state/held';
import { useSends } from '@/state/send';
import { EmptyState } from '@/ui/Notice';
import styles from './sections.module.css';

/** What happened on the wire, one round trip at a time. */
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
          // With an incomplete response the body section has nothing to show.
          withReceivedBody={!response}
        />
      ))}
    </div>
  );
}
