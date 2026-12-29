import clsx from 'clsx';
import { ChevronRight } from 'lucide-react';
import type { RunItemInfo, RunRow } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { ItemName } from '@/ui/ItemName';
import { Badge, MethodLabel, StatusBadge } from '@/ui/Labels';
import { outcomeWords, problemText, roughMs } from '../words';
import styles from './RowList.module.css';
import type { Line } from './rows';

export const lapName = ({ iteration }: { iteration: number }) =>
  t('Iteration {number}', { number: iteration + 1 });

/** The name row of an iteration. */
export function Lap({ line }: { line: Extract<Line, { type: 'lap' }> }) {
  return (
    <>
      <ChevronRight
        size={13}
        aria-hidden
        className={clsx(styles.arrow, line.open && styles.open)}
      />
      <span className={styles.name}>{lapName(line)}</span>
      {line.bad > 0 && (
        <span className={styles.bad}>{t('{count} failed', { count: formatNumber(line.bad) })}</span>
      )}
      <span className={styles.fact}>
        {t('{count} {count:request|requests}', { count: formatNumber(line.count) })}
      </span>
    </>
  );
}

/** One request that ran. */
export function Row({ row, item }: { row: RunRow; item: RunItemInfo | undefined }) {
  const { outcome, status, elapsed, size, passed, tests, attempt, problem, warnings } = row;
  const { icon: Icon, label, tone } = outcomeWords(outcome);
  return (
    <>
      <Icon size={14} role="img" aria-label={label} className={clsx(styles.icon, styles[tone])} />
      <MethodLabel method={item?.method ?? 'GET'} short column />
      <span className={styles.title}>
        <span className={styles.own}>{item && <ItemName name={item.name} />}</span>
        {problem && (
          <span className={styles.problem} title={problemText(row)}>
            {problemText(row)}
          </span>
        )}
      </span>
      {attempt > 1 && (
        <Badge tone="warn" title={t('Sent {count} times', { count: attempt })}>
          {t('attempt {count}', { count: attempt })}
        </Badge>
      )}
      {warnings > 0 && (
        <Badge tone="warn" title={t('{count} {count:warning|warnings}', { count: warnings })}>
          !
        </Badge>
      )}
      {tests > 0 && (
        <span
          className={clsx(styles.tests, passed < tests && styles.error)}
          title={t('{passed} of {total} tests passed', { passed, total: tests })}
        >
          {passed}/{tests}
        </span>
      )}
      {status !== null && <StatusBadge status={status} />}
      <span className={styles.time}>{status === null ? '' : roughMs(elapsed)}</span>
      <span className={styles.size}>{status === null ? '' : formatBytes(size)}</span>
    </>
  );
}
