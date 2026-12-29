import clsx from 'clsx';
import type { TimingsView } from '@/engine/api';
import { t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { phasesOf, slowestOf } from './phases';
import styles from './Timeline.module.css';

interface Props {
  timings: TimingsView;
  /** The connection was already open, so there are no first phases. */
  reused?: boolean;
}

/** One line per phase, its bar starting where the previous one ended. */
export function Timeline({ timings, reused = false }: Props) {
  const { total } = timings;
  const phases = phasesOf(timings);
  const slowest = slowestOf(phases);
  let at = 0;
  const share = (ms: number) => `${total ? (ms / total) * 100 : 0}%`;
  return (
    <div className={styles.timeline}>
      {phases.map((phase) => {
        const { id, name, ms } = phase;
        const left = at;
        at += ms;
        return (
          <div key={id} className={clsx(styles.row, phase === slowest && styles.slowest)}>
            <span className={styles.name}>{name}</span>
            <span className={styles.track} aria-hidden>
              <span className={styles.bar} style={{ left: share(left), width: share(ms) }} />
            </span>
            <span className={styles.length}>{formatMs(ms)}</span>
          </div>
        );
      })}
      <div className={styles.total}>
        <span className={styles.name}>{t('Total')}</span>
        <span />
        <span className={styles.length}>{formatMs(total)}</span>
      </div>
      {slowest && phases.length > 1 && (
        <p className={styles.note}>
          {t('Slowest: {phase}, {percent}% of the total time.', {
            phase: slowest.name,
            percent: Math.min(100, Math.round((slowest.ms / total) * 100)),
          })}
        </p>
      )}
      {reused && (
        <p className={styles.note}>
          {t('Reused an open connection, so there was no address lookup or handshake.')}
        </p>
      )}
    </div>
  );
}
