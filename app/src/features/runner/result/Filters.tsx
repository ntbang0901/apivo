import { formatNumber, t } from '@/i18n';
import { SearchField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import type { Loaded } from '../runs';
import styles from './Filters.module.css';
import { changeLook, useLook } from './look';
import type { Filter } from './rows';

/** Chooses which kind of result to view. Kinds with no rows are hidden, to keep the button row short. */
export function Filters({ loaded: { entry } }: { loaded: Loaded }) {
  const { id: run, counts } = entry;
  const { filter, query, comparison } = useLook(run);
  const choices: [Filter, string, number][] = [
    ['all', t('All'), counts.done],
    ['failed', t('Failed'), counts.failed],
    ['error', t('Send errors'), counts.errors],
    ['passed', t('Passed'), counts.passed],
    ['skipped', t('Skipped'), counts.skipped],
    ['warned', t('With warnings'), counts.warned],
    ['broken', t('Newly failed'), comparison?.broken.length ?? 0],
    ['fixed', t('Newly fixed'), comparison?.fixed.length ?? 0],
  ];
  return (
    <div className={styles.bar}>
      <Segmented
        label={t('Filter results')}
        value={filter}
        options={choices
          .filter(([value, , count]) => count > 0 || value === 'all' || value === filter)
          .map(([value, name, count]) => ({ value, label: `${name} ${formatNumber(count)}` }))}
        onChange={(filter) => changeLook(run, { filter })}
      />
      <SearchField
        label={t('Search by request name')}
        value={query}
        onChange={(query) => changeLook(run, { query })}
        className={styles.search}
      />
    </div>
  );
}
