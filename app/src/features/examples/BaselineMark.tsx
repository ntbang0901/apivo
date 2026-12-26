import { Flag } from 'lucide-react';
import { t } from '@/i18n';
import styles from './ExampleHead.module.css';

/** Ví dụ này là mốc của request. */
export function BaselineMark() {
  return (
    <span className={styles.baseline} title={t('Mỗi lần gửi lại đều được so với ví dụ này')}>
      <Flag size={11} aria-hidden />
      {t('Mốc')}
    </span>
  );
}
