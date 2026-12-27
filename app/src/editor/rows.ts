import { useEffect, useRef } from 'react';
import { t } from '@/i18n';
import { toast } from '@/ui/toast';

export interface RowSlot<T> {
  key: string;
  row: T;
  /** Dòng trống ở cuối bảng, chưa nằm trong dữ liệu. */
  extra: boolean;
}

interface Options<T> {
  rows: T[];
  onChange: (rows: T[]) => void;
  blank: () => T;
  /** Bảng có số dòng cố định thì không có dòng trống ở cuối. */
  fixed?: boolean;
}

let nextKey = 0;
const newKey = () => `row-${nextKey++}`;

/**
 * Sửa một danh sách theo từng dòng. Dữ liệu không có ID, nên hook này giữ khóa cho từng dòng để
 * con trỏ không nhảy khi thêm, xóa hay đổi chỗ.
 */
export function useRows<T extends object>({ rows, onChange, blank, fixed = false }: Options<T>) {
  const keys = useRef<string[]>([]);
  // Nút hoàn tác còn đó sau khi người dùng sửa tiếp, nên phải chèn lại vào bảng mới nhất.
  const latest = useRef({ rows, onChange });
  latest.current = { rows, onChange };
  // Bảng bị gỡ ra (đổi mục, sửa dạng chữ) thì bản đang nhớ thành cũ: chèn vào đó sẽ chép đè
  // những gì sửa sau này, nên cất nút hoàn tác theo bảng.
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
    /** Sửa dòng trống ở cuối là thêm một dòng mới. */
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
      const action = { label: t('Hoàn tác'), run };
      offers.current.push(toast(t('Đã xóa một dòng'), { action }));
    },
    /** `over` thì những dòng mới thế chỗ dòng đang đứng, vì dòng đó còn trống. */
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
