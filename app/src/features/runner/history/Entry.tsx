import clsx from 'clsx';
import type { RunEntry } from '@/engine/api';
import { momentOf } from '@/features/parts/days';
import { formatNumber, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { useTree } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';
import { Badge } from '@/ui/Labels';
import { badOf, sourceName, stateWords } from '../words';
import styles from './RunList.module.css';

interface EntryProps {
  entry: RunEntry;
  today: number;
  /** Collection chứa thứ đã chạy, khi danh sách có nhiều collection. */
  inside: string | null;
}

/** Một lần chạy trong danh sách. */
export function Entry({ entry, today, inside }: EntryProps) {
  const { name, at, counts, elapsed, environmentName, source, state } = entry;
  const { label, tone, icon: Icon } = stateWords(entry);
  const collection = useTree(({ nodes }) => (inside ? nodes[inside]?.name : undefined));
  const bad = badOf(counts);
  const about = [
    momentOf(at, today),
    environmentName,
    collection !== name && collection,
    source !== 'app' && sourceName(source),
  ];
  return (
    <>
      <Icon size={16} role="img" aria-label={label} className={clsx(styles.icon, styles[tone])} />
      <span className={styles.main}>
        <span className={styles.name}>{namedOr(name)}</span>
        <span className={styles.about}>{about.filter(Boolean).join(' · ')}</span>
      </span>
      {state !== 'completed' && <Badge tone={tone}>{label}</Badge>}
      {bad > 0 && (
        <span className={styles.bad}>{t('{count} failed', { count: formatNumber(bad) })}</span>
      )}
      <span className={styles.number}>
        {t('{passed}/{total} passed', {
          passed: formatNumber(counts.passed),
          total: formatNumber(counts.planned),
        })}
      </span>
      <span className={styles.number}>{state !== 'running' && formatMs(elapsed)}</span>
    </>
  );
}
