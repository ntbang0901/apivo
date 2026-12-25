import type { ReactNode } from 'react';
import styles from './Line.module.css';

export function Group({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className={styles.group} aria-label={title}>
      {title && <h3 className={styles.title}>{title}</h3>}
      {children}
    </section>
  );
}

interface Props {
  title: string;
  hint?: ReactNode;
  children: ReactNode;
}

/** Một cài đặt: tên và lời giải thích bên trái, chỗ chỉnh bên phải. */
export function Line({ title, hint, children }: Props) {
  return (
    <div className={styles.line}>
      <div className={styles.words}>
        {title}
        {hint && <span className={styles.hint}>{hint}</span>}
      </div>
      <div className={styles.control}>{children}</div>
    </div>
  );
}

/** Chỗ cho `Switch`, vốn đã có sẵn tên và lời giải thích. */
export function SwitchLine({ children }: { children: ReactNode }) {
  return <div className={styles.switch}>{children}</div>;
}
