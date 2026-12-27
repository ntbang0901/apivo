import { type ReactNode, useContext } from 'react';
import { createPortal } from 'react-dom';
import styles from './SidebarFrame.module.css';
import { SectionSlot } from './sectionSlot';

interface Props {
  title: string;
  actions?: ReactNode;
  /** Ô tìm hoặc bộ lọc, đứng yên khi danh sách cuộn. */
  filter?: ReactNode;
  children: ReactNode;
}

/** Khung chung của mọi mục trong thanh bên. */
export function SidebarFrame({ title, actions, filter, children }: Props) {
  const slot = useContext(SectionSlot);
  // Trong mục gập thì đầu mục đã có tên, và ô lọc dùng chung ở trên cùng thay cho ô riêng.
  if (slot !== undefined) {
    return (
      <>
        {slot && actions && createPortal(actions, slot)}
        <div className={styles.body}>{children}</div>
      </>
    );
  }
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
