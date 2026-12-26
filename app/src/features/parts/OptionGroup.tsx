import type { ReactNode } from 'react';
import styles from './OptionGroup.module.css';

/** Một nhóm ô cấu hình có tên, dùng ở cấu hình của lần chạy. */
export function OptionGroup({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.group}>
      <h3 className={styles.title}>{title}</h3>
      {children}
    </section>
  );
}
