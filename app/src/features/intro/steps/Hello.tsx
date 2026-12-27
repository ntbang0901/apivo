import { t } from '@/i18n';
import { LanguagePicker, ThemePicker } from '../../parts/lookPickers';
import styles from './steps.module.css';

export function Hello() {
  return (
    <>
      <p className={styles.lead}>
        {t('Gửi request, viết test, lưu mọi thứ thành file trên máy bạn.')}
      </p>
      <p className={styles.note}>
        {t('Không cần tài khoản. Request, môi trường và lịch sử đều nằm trên máy này.')}
      </p>
      <div className={styles.look}>
        <span aria-hidden>{t('Ngôn ngữ')}</span>
        <LanguagePicker />
        <span aria-hidden>{t('Nền')}</span>
        <ThemePicker />
      </div>
    </>
  );
}
