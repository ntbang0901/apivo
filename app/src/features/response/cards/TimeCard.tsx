import clsx from 'clsx';
import type { SendReport } from '@/engine/api';
import { phasesOf, slowestOf } from '@/features/parts/phases';
import { t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { MethodLabel, StatusBadge } from '@/ui/Labels';
import { CopyValue } from './CopyValue';
import styles from './cards.module.css';

export function TimeCard({ report: { hops, elapsed } }: { report: SendReport }) {
  const last = hops.at(-1);
  if (!last) return null;
  return (
    <div className={styles.card}>
      <div className={styles.head}>
        <strong>{t('Time')}</strong>
        <CopyValue className={styles.total}>{formatMs(elapsed)}</CopyValue>
      </div>
      {hops.length > 1 && (
        <section className={styles.hops}>
          <strong>{t('{count} {count:round trip|round trips}', { count: hops.length })}</strong>
          {hops.map(({ method, url, maskedUrl, response, timings }, index) => (
            <div key={index} className={styles.hop}>
              <MethodLabel method={method} />
              <span className={styles.url}>{maskedUrl ?? url}</span>
              {response && <StatusBadge status={response.status} />}
              <span className={styles.number}>{formatMs(timings.total)}</span>
            </div>
          ))}
          <strong>{t('Last round trip')}</strong>
        </section>
      )}
      <Phases hop={last} />
      {last.connection?.reused && (
        <p className={styles.advice}>
          {t('Reused an open connection, so there was no address lookup or handshake.')}
        </p>
      )}
    </div>
  );
}

/** One line per phase, its bar starting where the previous one ended. */
function Phases({ hop: { timings } }: { hop: SendReport['hops'][number] }) {
  const phases = phasesOf(timings);
  const slowest = slowestOf(phases);
  const share = (ms: number) => `${timings.total ? (ms / timings.total) * 100 : 0}%`;
  let at = 0;
  return (
    <dl className={styles.phases}>
      {phases.map((phase) => {
        const left = at;
        at += phase.ms;
        return (
          <div key={phase.id} className={clsx(phase === slowest && styles.slowest)}>
            <dt>{phase.name}</dt>
            <dd aria-hidden>
              <span className={styles.track}>
                <span style={{ left: share(left), width: share(phase.ms) }} />
              </span>
            </dd>
            <dd>
              <CopyValue>{formatMs(phase.ms)}</CopyValue>
            </dd>
          </div>
        );
      })}
    </dl>
  );
}
