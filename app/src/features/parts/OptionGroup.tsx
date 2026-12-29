import type { ReactNode } from 'react';
import styles from './OptionGroup.module.css';

/** A named group of settings, used in the run configuration. */
export function OptionGroup({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.group}>
      <h3 className={styles.title}>{title}</h3>
      {children}
    </section>
  );
}
