import { useEffect } from 'react';

/** The upper section row is for editing, the lower one belongs to the result. */
export type SectionRow = 'edit' | 'answer';

interface Row {
  ids: string[];
  open: (section: string) => void;
}

/** The section rows showing, per item. Each section decides whether it shows, so only that row knows. */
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

/** Whether there is a section at `index` to open. */
export const hasSectionAt = (row: SectionRow, id: string | null, index: number): boolean =>
  id !== null && index < (rows.get(`${row} ${id}`)?.ids.length ?? 0);

export function openSectionAt(row: SectionRow, id: string | null, index: number): void {
  const found = rows.get(`${row} ${id}`);
  const section = found?.ids[index];
  if (section) found.open(section);
}
