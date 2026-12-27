import { t } from '@/i18n';
import { useSlow } from './delay';
import styles from './Skeleton.module.css';

/** Bề ngang của từng thanh, tính bằng phần trăm, không đều nhau để giống chữ thật. */
const WIDTHS = [62, 84, 48, 73, 56];

/** Chỗ giữ cho nội dung sắp hiện. `rows` là danh sách hay cây, `lines` là chữ của một response. */
export function Skeleton({ shape = 'rows' }: { shape?: 'rows' | 'lines' }) {
  const isSlow = useSlow(true);
  return (
    <div role="status" className={styles.skeleton}>
      {isSlow && (
        <>
          <span className="sr-only">{t('Đang tải')}</span>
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
