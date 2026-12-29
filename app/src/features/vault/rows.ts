import type { VaultItemView, VaultUse } from '@/engine/api';
import { fold } from '@/search/match';

export type Show = 'all' | 'empty' | 'off' | 'linked';

export interface Order {
  by: 'name' | 'usedAt';
  down: boolean;
}

/** Names sort alphabetically on first press, last use most recent first. */
export const nextOrder = (now: Order, by: Order['by']): Order =>
  now.by === by ? { by, down: !now.down } : { by, down: by === 'usedAt' };

const names = new Intl.Collator('vi', { numeric: true, sensitivity: 'base' });

interface Wanted {
  query: string;
  show: Show;
  order: Order;
  /** Only items taken from this store. */
  store?: string | null;
}

const kindOf: Record<Show, (item: VaultItemView) => boolean> = {
  all: () => true,
  empty: (item) => !item.hasValue,
  off: (item) => !item.enabled,
  linked: (item) => item.store !== null,
};

export function shownItems(
  items: VaultItemView[],
  { query, show, order, store = null }: Wanted,
): VaultItemView[] {
  const wanted = fold(query.trim());
  const fits = (item: VaultItemView) =>
    kindOf[show](item) &&
    (store === null || item.store === store) &&
    [item.name, item.note, ...item.domains, item.place ?? '', item.storeName ?? ''].some((text) =>
      fold(text).includes(wanted),
    );
  const byName = (a: VaultItemView, b: VaultItemView) => names.compare(a.name, b.name);
  const compare =
    order.by === 'name'
      ? byName
      : (a: VaultItemView, b: VaultItemView) => (a.usedAt ?? 0) - (b.usedAt ?? 0) || byName(b, a);
  const sorted = items.filter(fits).toSorted(compare);
  return order.down ? sorted.toReversed() : sorted;
}

export function usesByName(uses: VaultUse[]): Map<string, VaultUse[]> {
  const found = new Map<string, VaultUse[]>();
  for (const use of uses) found.set(use.name, [...(found.get(use.name) ?? []), use]);
  return found;
}

/** Each line or comma is one host. */
export const domainsIn = (text: string): string[] =>
  text.split(/[\n,;]/).flatMap((one) => one.trim() || []);

/** A suggested name already in the vault gets a number appended. */
export function freeName(name: string, items: VaultItemView[]): string {
  const taken = new Set(items.map((item) => item.name));
  if (!taken.has(name)) return name;
  for (let count = 2; ; count++) if (!taken.has(`${name} ${count}`)) return `${name} ${count}`;
}
