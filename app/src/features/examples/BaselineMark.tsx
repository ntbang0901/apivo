import { Flag } from 'lucide-react';
import { t } from '@/i18n';
import styles from './ExampleHead.module.css';

/** This example is the request's baseline. */
export function BaselineMark() {
  return (
    <span className={styles.baseline} title={t('Every new send is compared with this example')}>
      <Flag size={11} aria-hidden />
      {t('Baseline')}
    </span>
  );
}
