import type { ReactNode } from 'react';
import styles from './SidebarFrame.module.css';

interface Props {
  title: string;
  actions?: ReactNode;
  /** Ô tìm hoặc bộ lọc, đứng yên khi danh sách cuộn. */
  filter?: ReactNode;
  children: ReactNode;
}

/** Khung chung của mọi mục trong thanh bên. */
export function SidebarFrame({ title, actions, filter, children }: Props) {
  return (
    <section className={styles.frame} aria-label={title}>
      <header className={styles.header}>
        <h2 className={styles.title}>{title}</h2>
        {actions}
      </header>
      {filter && <div className={styles.filter}>{filter}</div>}
      <div className={styles.body}>{children}</div>
    </section>
  );
}
