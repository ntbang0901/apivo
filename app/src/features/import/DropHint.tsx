import { FolderInput } from 'lucide-react';
import { t } from '@/i18n';
import styles from './DropHint.module.css';

/** Lời phủ lên cửa sổ trong lúc đang kéo file. */
export function DropHint() {
  return (
    <div className={styles.hint}>
      <FolderInput size={40} strokeWidth={1.5} aria-hidden />
      <strong>{t('Thả vào đây để nhập')}</strong>
      <span>{t('Bạn được xem trước, chưa có gì bị ghi.')}</span>
    </div>
  );
}
