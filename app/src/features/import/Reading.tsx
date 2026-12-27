import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { BusyLine } from '@/ui/Spinner';
import styles from './Reading.module.css';
import { stopReading } from './state';

export function Reading() {
  return (
    <BusyLine
      className={styles.reading}
      actions={
        <Button size="sm" onClick={stopReading}>
          {t('Dừng')}
        </Button>
      }
    >
      {t('Đang đọc…')}
    </BusyLine>
  );
}
