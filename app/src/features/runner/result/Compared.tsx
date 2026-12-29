import { ArrowUpRight } from 'lucide-react';
import type { RunComparison } from '@/engine/api';
import { momentOf, useToday } from '@/features/parts/days';
import { formatNumber, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import type { Loaded } from '../runs';
import { Block } from './Block';
import { changeLook } from './look';
import styles from './Overview.module.css';

/** What differs from the previous run of the same things. */
export function Compared({ loaded, comparison }: { loaded: Loaded; comparison: RunComparison }) {
  const today = useToday();
  const { other, broken, fixed, slower } = comparison;
  const { entry, items } = loaded;
  const when = momentOf(other.at, today);
  // With a different environment a new failure is not necessarily from a change, so that has to be said.
  const title =
    other.environment === entry.environment
      ? t('Compared with {when}', { when })
      : other.environment
        ? t('Compared with {when}, in the {name} environment', {
            when,
            name: other.environmentName,
          })
        : t('Compared with {when}, with no environment', { when });
  const show = (filter: 'broken' | 'fixed') => changeLook(entry.id, { filter, query: '' });
  const isSame = !broken.length && !fixed.length && !slower.length;
  return (
    <Block title={title}>
      {isSame && (
        <p className={styles.quiet}>{t('No difference: the same rows passed and failed.')}</p>
      )}
      {(broken.length > 0 || fixed.length > 0) && (
        <div className={styles.changes}>
          {broken.length > 0 && (
            <Button size="sm" onClick={() => show('broken')}>
              <span className={styles.worse}>
                {t('{count} newly failed', { count: formatNumber(broken.length) })}
              </span>
            </Button>
          )}
          {fixed.length > 0 && (
            <Button size="sm" onClick={() => show('fixed')}>
              <span className={styles.better}>
                {t('{count} newly fixed', { count: formatNumber(fixed.length) })}
              </span>
            </Button>
          )}
        </div>
      )}
      {slower.length > 0 && (
        <ul className={styles.list} aria-label={t('Much slower')}>
          {slower.slice(0, 5).map(({ item, before, now }) => (
            <li key={item} className={styles.slower}>
              <ArrowUpRight size={13} aria-hidden className={styles.worse} />
              <span className={styles.name}>{namedOr(items[item]?.name)}</span>
              <span className={styles.number}>
                {t('slower, {before} to {now}', {
                  before: formatMs(before),
                  now: formatMs(now),
                })}
              </span>
            </li>
          ))}
        </ul>
      )}
    </Block>
  );
}
