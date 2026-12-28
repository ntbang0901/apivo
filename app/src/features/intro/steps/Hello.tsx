import { t } from '@/i18n';
import { LanguagePicker, ThemePicker } from '../../parts/lookPickers';
import styles from './steps.module.css';

export function Hello() {
  return (
    <>
      <p className={styles.lead}>
        {t('Send requests, write tests, and keep everything as files on your machine.')}
      </p>
      <p className={styles.note}>
        {t('No account needed. Your requests, environments and history stay on this machine.')}
      </p>
      <div className={styles.look}>
        <span aria-hidden>{t('Language')}</span>
        <LanguagePicker />
        <span aria-hidden>{t('Theme')}</span>
        <ThemePicker />
      </div>
    </>
  );
}
