import { RotateCcw } from 'lucide-react';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import styles from './ResetMark.module.css';

/** Dấu của một cài đặt khác mặc định. Nơi đặt nó phải là `position: relative` và chừa lề trái. */
export function ResetMark({ name, onReset }: { name: string; onReset: () => void }) {
  return (
    <IconButton
      data-reset
      label={t('Changed. Reset to default: {name}', { name })}
      icon={RotateCcw}
      size="sm"
      className={styles.mark}
      onClick={onReset}
    />
  );
}
