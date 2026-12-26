import type { SearchHit, SearchItem, SearchResult } from '@/engine/api';

/** Một dòng của danh sách kết quả: tên phần tử, một chỗ khớp, hoặc số chỗ không hiện hết. */
export type Row =
  | { type: 'item'; key: string; item: SearchItem }
  | { type: 'hit'; key: string; item: SearchItem; hit: SearchHit }
  | { type: 'more'; key: string; item: SearchItem; count: number };

export const keyOf = (id: string, { pointer, from }: Pick<SearchHit, 'pointer' | 'from'>) =>
  `${id} ${pointer}@${from}`;

export function rowsOf(result: SearchResult | null, folded: Record<string, true>): Row[] {
  return (result?.items ?? []).flatMap((item): Row[] => {
    const head: Row = { type: 'item', key: item.id, item };
    if (folded[item.id]) return [head];
    const count = item.total - item.hits.length;
    return [
      head,
      ...item.hits.map((hit): Row => ({ type: 'hit', key: keyOf(item.id, hit), item, hit })),
      ...(count > 0 ? [{ type: 'more' as const, key: `${item.id} more`, item, count }] : []),
    ];
  });
}

const secrets = ({ hits }: SearchItem) => hits.filter(({ secret }) => secret).length;

/** Số chỗ sẽ được thay, sau khi trừ những chỗ bỏ chọn. */
export function countChosen(result: SearchResult | null, skipped: Record<string, true>): number {
  if (!result) return 0;
  let count = result.replaceable;
  for (const item of result.items) {
    if (skipped[item.id]) count -= item.total - secrets(item);
    else count -= item.hits.filter((hit) => !hit.secret && skipped[keyOf(item.id, hit)]).length;
  }
  return count;
}

/** Các chỗ bỏ chọn, ở dạng phần ruột đọc được. */
export function skippedPlaces(result: SearchResult, skipped: Record<string, true>) {
  return result.items.flatMap((item) => {
    if (skipped[item.id]) return [{ id: item.id }];
    const hits = item.hits.filter((hit) => skipped[keyOf(item.id, hit)]);
    if (!hits.length) return [];
    return [{ id: item.id, hits: hits.map(({ pointer, from }) => ({ pointer, from })) }];
  });
}

export const isOn = ({ item, key }: Row, skipped: Record<string, true>): boolean =>
  !skipped[item.id] && !skipped[key];

/** Trạng thái ô chọn của cả phần tử. */
export function choiceOf(item: SearchItem, skipped: Record<string, true>): 'all' | 'some' | 'none' {
  if (skipped[item.id]) return 'none';
  const hits = item.hits.filter(({ secret }) => !secret);
  const off = hits.filter((hit) => skipped[keyOf(item.id, hit)]).length;
  if (!off) return 'all';
  return off === hits.length && item.total === item.hits.length ? 'none' : 'some';
}

/** Bỏ chọn hoặc chọn lại một phần tử hay một chỗ. */
export function toggled(
  skipped: Record<string, true>,
  row: Row,
  chosen: boolean,
): Record<string, true> {
  const { item } = row;
  const next = { ...skipped };
  if (row.type !== 'hit') {
    for (const hit of item.hits) delete next[keyOf(item.id, hit)];
    if (chosen) delete next[item.id];
    else next[item.id] = true;
    return next;
  }
  if (next[item.id]) {
    // Cả phần tử đang bị bỏ: chọn lại một chỗ thì các chỗ khác vẫn phải bị bỏ.
    delete next[item.id];
    for (const hit of item.hits) next[keyOf(item.id, hit)] = true;
  }
  if (chosen) delete next[row.key];
  else next[row.key] = true;
  return next;
}
