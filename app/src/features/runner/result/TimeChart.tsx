import type { TimeBucket } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { Tooltip } from '@/ui/Tooltip';
import styles from './TimeChart.module.css';

/** Bao nhiêu request trả lời trong từng khoảng thời gian. */
export function TimeChart({ buckets }: { buckets: TimeBucket[] }) {
  const most = Math.max(...buckets.map(({ count }) => count), 1);
  if (buckets.length < 2) return null;
  return (
    <ul className={styles.chart} aria-label={t('Response time distribution')}>
      {buckets.map(({ to, count }, index) => {
        const from = formatMs(buckets[index - 1]?.to ?? 0);
        const words =
          to === null
            ? t('{count} {count:request|requests} over {from}', {
                count: formatNumber(count),
                from,
              })
            : t('{count} {count:request|requests} from {from} to {to}', {
                count: formatNumber(count),
                from,
                to: formatMs(to),
              });
        return (
          <Tooltip key={String(to)} content={words} side="top">
            <li aria-label={words} className={styles.column}>
              <span
                className={styles.bar}
                style={{ height: count ? `max(2px, ${(count / most) * 100}%)` : 0 }}
              />
              {(index === 0 || index === buckets.length - 1 || index % 3 === 0) && (
                <span className={styles.label} aria-hidden>
                  {to === null ? `> ${from}` : formatMs(to)}
                </span>
              )}
            </li>
          </Tooltip>
        );
      })}
    </ul>
  );
}
