import { Copy } from 'lucide-react';
import type { ReactNode } from 'react';
import { t } from '@/i18n';
import { copyText } from '@/ui/copy';
import styles from './cards.module.css';

interface Props {
  /** The text copied, when it differs from the text shown. */
  text?: string;
  children: ReactNode;
  className?: string | undefined;
}

/** A value in a card, click to copy. */
export function CopyValue({ text, children, className }: Props) {
  const plain = text ?? (typeof children === 'string' ? children : '');
  return (
    <button
      type="button"
      title={t('Click to copy')}
      className={className ? `${styles.value} ${className}` : styles.value}
      onClick={() => void copyText(plain)}
    >
      <span>{children}</span>
      <Copy size={13} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
    </button>
  );
}
