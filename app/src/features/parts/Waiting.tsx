import { t } from '@/i18n';
import { Spinner } from '@/ui/Spinner';
import styles from './Waiting.module.css';

/** Vòng quay chỉ hiện khi phải đợi thật, để việc xong ngay không làm màn hình nháy. */
export function Waiting() {
  return (
    <div role="status" aria-label={t('Đang tải')} className={styles.waiting}>
      <Spinner size={18} />
    </div>
  );
}
