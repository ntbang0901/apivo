import { RotateCcw } from 'lucide-react';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import styles from './ResetMark.module.css';

/**
 * The mark of a setting differing from the default. Its container must be `position: relative` and leave a
 * left margin.
 */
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
