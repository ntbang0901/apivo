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

/** Khác gì so với lần chạy trước đó của cùng những thứ này. */
export function Compared({ loaded, comparison }: { loaded: Loaded; comparison: RunComparison }) {
  const today = useToday();
  const { other, broken, fixed, slower } = comparison;
  const { entry, items } = loaded;
  const when = momentOf(other.at, today);
  // Khác môi trường thì mới hỏng chưa chắc là do sửa sai, nên phải nói ra.
  const title =
    other.environment === entry.environment
      ? t('So với lần {when}', { when })
      : other.environment
        ? t('So với lần {when}, ở môi trường {name}', { when, name: other.environmentName })
        : t('So với lần {when}, khi không dùng môi trường nào', { when });
  const show = (filter: 'broken' | 'fixed') => changeLook(entry.id, { filter, query: '' });
  const isSame = !broken.length && !fixed.length && !slower.length;
  return (
    <Block title={title}>
      {isSame && (
        <p className={styles.quiet}>{t('Không có gì khác: vẫn những dòng đó đạt và hỏng.')}</p>
      )}
      {(broken.length > 0 || fixed.length > 0) && (
        <div className={styles.changes}>
          {broken.length > 0 && (
            <Button size="sm" onClick={() => show('broken')}>
              <span className={styles.worse}>
                {t('{count} dòng mới hỏng', { count: formatNumber(broken.length) })}
              </span>
            </Button>
          )}
          {fixed.length > 0 && (
            <Button size="sm" onClick={() => show('fixed')}>
              <span className={styles.better}>
                {t('{count} dòng mới hết hỏng', { count: formatNumber(fixed.length) })}
              </span>
            </Button>
          )}
        </div>
      )}
      {slower.length > 0 && (
        <ul className={styles.list} aria-label={t('Chậm đi nhiều')}>
          {slower.slice(0, 5).map(({ item, before, now }) => (
            <li key={item} className={styles.slower}>
              <ArrowUpRight size={13} aria-hidden className={styles.worse} />
              <span className={styles.name}>{namedOr(items[item]?.name)}</span>
              <span className={styles.number}>
                {t('chậm đi, {before} thành {now}', {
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
