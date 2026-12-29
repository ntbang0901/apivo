import { type ReactNode, useContext } from 'react';
import { createPortal } from 'react-dom';
import styles from './SidebarFrame.module.css';
import { SectionSlot } from './sectionSlot';

interface Props {
  title: string;
  actions?: ReactNode;
  /** The search box or filter, staying put while the list scrolls. */
  filter?: ReactNode;
  children: ReactNode;
}

/** The shared frame of every sidebar section. */
export function SidebarFrame({ title, actions, filter, children }: Props) {
  const slot = useContext(SectionSlot);
  // In a collapsible section the header already has the name, and the shared filter on top replaces its own.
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
