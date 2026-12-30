import { Copy } from 'lucide-react';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { confirm } from '@/ui/dialogs';
import styles from './server.module.css';

/** A value the server shows only this once, with its copy button. */
export function Secret({
  label,
  value,
  copyLabel = t('Copy {what}', { what: label.toLowerCase() }),
  onCopied,
}: {
  label: string;
  value: string;
  copyLabel?: string;
  /** Left out when the dialog's main button does the copying. */
  onCopied?: () => void;
}) {
  return (
    <div className={styles.field}>
      <span>{label}</span>
      <code className={styles.secret}>{value}</code>
      {onCopied && (
        <Button
          size="sm"
          icon={Copy}
          onClick={async () => {
            if (await copyText(value)) onCopied();
          }}
        >
          {copyLabel}
        </Button>
      )}
    </div>
  );
}

/** Asked before closing on a value that was never copied or kept: it can't be shown again. */
export const loseIt = (what: string): Promise<boolean> =>
  confirm({
    title: t('Close without copying?'),
    message: t("{what} can't be shown again. You would have to make a new one.", { what }),
    confirmLabel: t('Close anyway'),
    danger: true,
  });
