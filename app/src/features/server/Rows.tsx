import { useVirtualizer } from '@tanstack/react-virtual';
import { createContext, type ReactNode, use, useRef, useState } from 'react';
import styles from './server.module.css';

/** What a row spreads on its `<tr>`, so its real height is known. */
export interface RowPlace {
  ref?: (row: HTMLTableRowElement | null) => void;
  'data-index'?: number;
}

type RowWork = (work: () => Promise<unknown>) => void;

const Working = createContext<RowWork>((work) => void work());

/** Runs something about the row this is in, fading the row until the server has answered. */
export const useRowWork = (): RowWork => use(Working);

/** Up to here every row is drawn, and the columns are as wide as what they hold. */
const FEW = 100;

/** The rows of a table on a page of the tab. Of many, only those on screen are drawn. */
export function Rows<T extends { id: string }>({
  items,
  head,
  children,
}: {
  items: T[];
  /** The heading cells. */
  head: ReactNode;
  children: (item: T, place: RowPlace) => ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const many = items.length > FEW;
  const list = useVirtualizer({
    enabled: many,
    count: items.length,
    getScrollElement: () => box.current?.parentElement ?? null,
    getItemKey: (index) => items[index]?.id ?? index,
    estimateSize: () => 49,
    scrollMargin: box.current?.offsetTop ?? 0,
    overscan: 10,
  });
  const shown = list.getVirtualItems();
  const top = many ? (shown[0]?.start ?? 0) - list.options.scrollMargin : 0;
  const end = (shown.at(-1)?.end ?? 0) - list.options.scrollMargin;
  return (
    <div ref={box} className={styles.scroll}>
      <table
        className={styles.table}
        data-many={many || undefined}
        aria-rowcount={items.length + 1}
      >
        <thead>
          <tr>{head}</tr>
        </thead>
        <tbody>
          {many && <Gap height={top} />}
          {many
            ? shown.map((row) =>
                children(items[row.index] as T, {
                  ref: list.measureElement,
                  'data-index': row.index,
                }),
              )
            : items.map((item) => children(item, {}))}
          {many && <Gap height={list.getTotalSize() - end} />}
        </tbody>
      </table>
    </div>
  );
}

/** One row. A second press while the first is still on its way does nothing. */
export function Row({
  name,
  place = {},
  children,
}: {
  name: string;
  place?: RowPlace;
  children: ReactNode;
}) {
  const [busy, setBusy] = useState(false);
  const run: RowWork = async (work) => {
    if (busy) return;
    setBusy(true);
    try {
      await work();
    } finally {
      setBusy(false);
    }
  };
  return (
    <Working value={run}>
      <tr aria-label={name} aria-busy={busy || undefined} {...place}>
        {children}
      </tr>
    </Working>
  );
}

const Gap = ({ height }: { height: number }) =>
  height > 0 && <tr className={styles.gap} style={{ height }} />;
