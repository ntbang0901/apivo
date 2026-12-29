import type { SearchHit, SearchItem, SearchResult } from '@/engine/api';

/** One row of the result list: an item name, a match, or the count not shown. */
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

/** The number of places to replace after subtracting unchecked ones. */
export function countChosen(result: SearchResult | null, skipped: Record<string, true>): number {
  if (!result) return 0;
  let count = result.replaceable;
  for (const item of result.items) {
    if (skipped[item.id]) count -= item.total - secrets(item);
    else count -= item.hits.filter((hit) => !hit.secret && skipped[keyOf(item.id, hit)]).length;
  }
  return count;
}

/** The unchecked places, in the form the engine reads. */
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

/** The checkbox state of a whole item. */
export function choiceOf(item: SearchItem, skipped: Record<string, true>): 'all' | 'some' | 'none' {
  if (skipped[item.id]) return 'none';
  const hits = item.hits.filter(({ secret }) => !secret);
  const off = hits.filter((hit) => skipped[keyOf(item.id, hit)]).length;
  if (!off) return 'all';
  return off === hits.length && item.total === item.hits.length ? 'none' : 'some';
}

/** Unchecks or rechecks an item or a place. */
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
    // The whole item is unchecked: rechecking one place must keep the others unchecked.
    delete next[item.id];
    for (const hit of item.hits) next[keyOf(item.id, hit)] = true;
  }
  if (chosen) delete next[row.key];
  else next[row.key] = true;
  return next;
}
