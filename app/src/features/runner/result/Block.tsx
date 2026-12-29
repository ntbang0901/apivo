import type { ReactNode } from 'react';
import styles from './Overview.module.css';

/** A named section of the summary page. */
export function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.block}>
      <h3 className={styles.title}>{title}</h3>
      {children}
    </section>
  );
}
