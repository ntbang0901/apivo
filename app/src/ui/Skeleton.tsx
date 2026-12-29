import { t } from '@/i18n';
import { useSlow } from './delay';
import styles from './Skeleton.module.css';

/** Each bar's width in percent, uneven to look like real text. */
const WIDTHS = [62, 84, 48, 73, 56];

/** A placeholder for content about to appear. `rows` is a list or tree, `lines` is a response's text. */
export function Skeleton({ shape = 'rows' }: { shape?: 'rows' | 'lines' }) {
  const isSlow = useSlow(true);
  return (
    <div role="status" className={styles.skeleton}>
      {isSlow && (
        <>
          <span className="sr-only">{t('Loading')}</span>
          <span className={styles.bars} data-shape={shape} data-waiting="skeleton" aria-hidden>
            {WIDTHS.map((width) => (
              <span key={width} className={styles.bar} style={{ width: `${width}%` }} />
            ))}
          </span>
        </>
      )}
    </div>
  );
}
