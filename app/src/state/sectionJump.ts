import { useEffect } from 'react';

/** Hàng mục phía trên là để soạn, hàng phía dưới là của kết quả. */
export type SectionRow = 'edit' | 'answer';

interface Row {
  ids: string[];
  open: (section: string) => void;
}

/** Các hàng mục đang hiện, theo phần tử. Mục nào hiện là do từng mục tự quyết nên chỉ hàng đó biết. */
const rows = new Map<string, Row>();

export function useSectionJump(
  row: SectionRow | undefined,
  id: string,
  ids: string[],
  open: (section: string) => void,
): void {
  useEffect(() => {
    if (!row) return;
    const key = `${row} ${id}`;
    const own = { ids, open };
    rows.set(key, own);
    return () => {
      if (rows.get(key) === own) rows.delete(key);
    };
  });
}

/** Có mục thứ `index` để mở không. */
export const hasSectionAt = (row: SectionRow, id: string | null, index: number): boolean =>
  id !== null && index < (rows.get(`${row} ${id}`)?.ids.length ?? 0);

export function openSectionAt(row: SectionRow, id: string | null, index: number): void {
  const found = rows.get(`${row} ${id}`);
  const section = found?.ids[index];
  if (section) found.open(section);
}
