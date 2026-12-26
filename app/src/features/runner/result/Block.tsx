import type { ReactNode } from 'react';
import styles from './Overview.module.css';

/** Một mục có tên của trang tổng kết. */
export function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.block}>
      <h3 className={styles.title}>{title}</h3>
      {children}
    </section>
  );
}
