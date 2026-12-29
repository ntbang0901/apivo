import { type ReactNode, useEffect, useState } from 'react';
import type { LinkState } from '@/engine/api';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import styles from './sync.module.css';

/** Reads again when anything about sync changes. */
export function useListed<T>(state: LinkState, read: () => Promise<T[]>): T[] {
  const [list, setList] = useState<T[]>([]);
  const { syncedAt, questions, held, phase } = state;
  // biome-ignore lint/correctness/useExhaustiveDependencies: these four values only say when to read again
  useEffect(() => {
    let stale = false;
    read()
      .then((found) => !stale && setList(found))
      .catch(() => {});
    return () => {
      stale = true;
    };
  }, [syncedAt, questions, held, phase]);
  return list;
}

export function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.section} aria-label={title}>
      <h3 className={styles.heading}>{title}</h3>
      {children}
    </section>
  );
}

export function Entry({ item, title, detail }: { item: string; title: string; detail: string }) {
  const content = (
    <>
      <span className={styles.name}>{title}</span>
      <span className={styles.dim}>{detail}</span>
    </>
  );
  if (!nodeOf(item)) return <div className={styles.row}>{content}</div>;
  return (
    <button type="button" className={styles.row} onClick={() => openItem(item)}>
      {content}
    </button>
  );
}
