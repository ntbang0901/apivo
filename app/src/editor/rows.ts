import { useEffect, useRef } from 'react';
import { t } from '@/i18n';
import { toast } from '@/ui/toast';

export interface RowSlot<T> {
  key: string;
  row: T;
  /** The blank row at the end of the table, not yet in the data. */
  extra: boolean;
}

interface Options<T> {
  rows: T[];
  onChange: (rows: T[]) => void;
  blank: () => T;
  /** A table with a fixed number of rows has no blank row at the end. */
  fixed?: boolean;
}

let nextKey = 0;
const newKey = () => `row-${nextKey++}`;

/**
 * Edits a list row by row. The data has no IDs, so this hook keeps a key per row so the cursor does not jump
 * on add, remove or reorder.
 */
export function useRows<T extends object>({ rows, onChange, blank, fixed = false }: Options<T>) {
  const keys = useRef<string[]>([]);
  // The undo button stays after further edits, so it has to insert back into the latest table.
  const latest = useRef({ rows, onChange });
  latest.current = { rows, onChange };
  // When the table is removed (section switch, text editing) the remembered copy goes stale: inserting into
  // it would overwrite later edits, so the undo button is tied to the table.
  const offers = useRef<(() => void)[]>([]);
  useEffect(
    () => () => {
      for (const hide of offers.current) hide();
    },
    [],
  );
  const wanted = rows.length + (fixed ? 0 : 1);
  while (keys.current.length < wanted) keys.current.push(newKey());
  keys.current.length = wanted;

  const list: RowSlot<T>[] = rows.map((row, index) => ({
    key: keys.current[index] ?? '',
    row,
    extra: false,
  }));
  if (!fixed) list.push({ key: keys.current.at(-1) ?? '', row: blank(), extra: true });

  return {
    list,
    /** Editing the blank row at the end adds a row. */
    update(index: number, change: Partial<T>): void {
      if (index >= rows.length) onChange([...rows, { ...blank(), ...change }]);
      else onChange(rows.map((row, at) => (at === index ? { ...row, ...change } : row)));
    },
    remove(index: number): void {
      const removed = rows[index];
      if (!removed) return;
      keys.current.splice(index, 1);
      onChange(rows.filter((_, at) => at !== index));
      const run = () => {
        const now = latest.current;
        now.onChange(now.rows.toSpliced(index, 0, removed));
      };
      const action = { label: t('Undo'), run };
      offers.current.push(toast(t('Row deleted'), { action }));
    },
    /** With `over` the new rows replace the current one, since it is still blank. */
    insert(index: number, added: T[], over = false): void {
      const gone = over && index < rows.length ? 1 : 0;
      keys.current.splice(index, gone, ...added.map(newKey));
      onChange(rows.toSpliced(index, gone, ...added));
    },
    move(from: number, to: number): void {
      if (from === to || from >= rows.length) return;
      const last = Math.min(to, rows.length - 1);
      keys.current.splice(last, 0, ...keys.current.splice(from, 1));
      const next = [...rows];
      next.splice(last, 0, ...next.splice(from, 1));
      onChange(next);
    },
  };
}
