import type { SendReport } from '@/engine/api';
import { Timeline } from '@/features/parts/Timeline';
import { t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { MethodLabel, StatusBadge } from '@/ui/Labels';
import styles from './cards.module.css';

export function TimeCard({ report: { hops, elapsed } }: { report: SendReport }) {
  const last = hops.at(-1);
  if (!last) return null;
  return (
    <>
      {hops.length > 1 && (
        <section className={styles.hops}>
          <strong>{t('{count} lượt đi về', { count: hops.length })}</strong>
          {hops.map(({ method, url, maskedUrl, response, timings }, index) => (
            <div key={index} className={styles.hop}>
              <MethodLabel method={method} />
              <span className={styles.url}>{maskedUrl ?? url}</span>
              {response && <StatusBadge status={response.status} />}
              <span className={styles.number}>{formatMs(timings.total)}</span>
            </div>
          ))}
          <div className={styles.sum}>
            <span>{t('Tổng cộng')}</span>
            <span className={styles.number}>{formatMs(elapsed)}</span>
          </div>
        </section>
      )}
      <strong>{hops.length > 1 ? t('Lượt cuối') : t('Thời gian từng chặng')}</strong>
      <Timeline timings={last.timings} reused={last.connection?.reused ?? false} />
    </>
  );
}
