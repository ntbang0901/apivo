import type { Row } from './rows';

/** Những dòng mà một việc sẽ làm trên đó: cùng loại với dòng được chỉ, theo thứ tự đang thấy. */
export interface Chosen {
  type: Row['type'];
  /** ID của phần tử, của nháp, hoặc của ví dụ. */
  ids: string[];
  /** Dòng được chỉ. */
  row: Row;
}

const idOf = ({ example, node }: Row): string => example?.id ?? node.id;

/** Dòng nằm ngoài vùng chọn thì chỉ tính một mình nó. Dòng đang bị lọc mất không bị đụng tới. */
export function chosenFrom(rows: Row[], selected: string[], row: Row): Chosen {
  const keys = new Set(selected.includes(row.key) ? selected : [row.key]);
  const same = rows.filter(
    (one) =>
      keys.has(one.key) &&
      one.type === row.type &&
      (row.type !== 'example' || one.node.id === row.node.id),
  );
  return { type: row.type, ids: same.map(idOf), row };
}
