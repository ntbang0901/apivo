import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Spinner } from '@/ui/Spinner';
import styles from './Reading.module.css';
import { stopReading } from './state';

/** Hiện sau một lúc, vì phần lớn file đọc xong ngay và nháy một cái chỉ làm rối mắt. */
export function Reading() {
  return (
    <div role="status" className={styles.reading}>
      <Spinner />
      <span className={styles.words}>{t('Đang đọc…')}</span>
      <Button size="sm" onClick={stopReading}>
        {t('Dừng')}
      </Button>
    </div>
  );
}
