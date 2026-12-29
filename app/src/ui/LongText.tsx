import { useState } from 'react';
import { formatNumber, t } from '@/i18n';
import styles from './LongText.module.css';

interface Props {
  text: string;
  /** Longer than this many characters is folded. */
  limit?: number;
}

/** Long text shows its start; one press shows all. */
export function LongText({ text, limit = 160 }: Props) {
  const [open, setOpen] = useState(false);
  if (text.length <= limit) return text;
  // Cutting in the middle of an emoji shows a broken character.
  const start = text.slice(0, limit).replace(/[\uD800-\uDBFF]$/, '');
  return (
    <>
      {open ? text : `${start}…`}{' '}
      <button
        type="button"
        aria-expanded={open}
        className={styles.more}
        onClick={(event) => {
          event.stopPropagation();
          setOpen(!open);
        }}
      >
        {open
          ? t('Show less')
          : t('Show all {count} characters', { count: formatNumber(text.length) })}
      </button>
    </>
  );
}
