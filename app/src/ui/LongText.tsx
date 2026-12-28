import { useState } from 'react';
import { formatNumber, t } from '@/i18n';
import styles from './LongText.module.css';

interface Props {
  text: string;
  /** Dài hơn số ký tự này thì gấp lại. */
  limit?: number;
}

/** Đoạn chữ dài hiện phần đầu, bấm một nút là thấy hết. */
export function LongText({ text, limit = 160 }: Props) {
  const [open, setOpen] = useState(false);
  if (text.length <= limit) return text;
  // Cắt giữa một emoji thì hiện ra ký tự hỏng.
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
