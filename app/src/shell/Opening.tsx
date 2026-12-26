import { t } from '@/i18n';
import { useSession } from '@/state/session';
import { lastPart } from '@/state/workspaces';
import { Spinner } from '@/ui/Spinner';
import styles from './Opening.module.css';

/** Cho biết workspace vừa chọn đang được đọc. Thường mở xong ngay nên chỉ hiện khi phải đợi. */
export function Opening() {
  const path = useSession((state) => state.opening);
  if (!path) return null;
  return (
    <span className={styles.opening} role="status">
      <Spinner size={13} />
      <span className={styles.name}>{t('Đang mở {name}…', { name: lastPart(path) })}</span>
    </span>
  );
}
