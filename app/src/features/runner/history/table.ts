import type { RunEntry, RunSource } from '@/engine/api';
import { fold } from '@/search/match';
import { pathTo } from '@/state/tree';
import { badOf } from '../words';

export type Verdict = 'all' | 'good' | 'bad' | 'cut';
export type Order = 'newest' | 'oldest' | 'longest' | 'worst' | 'name';

export interface Wanted {
  query: string;
  /** Trống là mọi thứ. */
  collection: string;
  environment: string;
  verdict: Verdict;
  source: RunSource | '';
  order: Order;
}

export const ANY: Wanted = {
  query: '',
  collection: '',
  environment: '',
  verdict: 'all',
  source: '',
  order: 'newest',
};

/** Lần chạy có đụng tới phần tử này không: chính nó, thứ nằm trong nó, hoặc thứ chứa nó. */
export const isAbout = (entry: RunEntry, id: string): boolean =>
  entry.targets.some(
    (target) =>
      target === id ||
      pathTo(target).some((node) => node.id === id) ||
      pathTo(id).some((node) => node.id === target),
  );

/** Collection của một lần chạy, theo tên lúc này trong cây. Lần nhập từ file thì không có. */
export const collectionOf = ({ targets }: RunEntry): string | null =>
  targets.map((target) => pathTo(target)[0]?.id).find(Boolean) ?? null;

export function verdictOf({ state, counts }: RunEntry): Verdict {
  if (state === 'completed') return badOf(counts) ? 'bad' : 'good';
  return state === 'stoppedOnFailure' || state === 'timedOut' ? 'bad' : 'cut';
}

const ORDERS: Record<Order, (a: RunEntry, b: RunEntry) => number> = {
  newest: (a, b) => b.at - a.at || b.id - a.id,
  oldest: (a, b) => a.at - b.at || a.id - b.id,
  longest: (a, b) => b.elapsed - a.elapsed,
  worst: (a, b) => badOf(b.counts) - badOf(a.counts),
  name: (a, b) => a.name.localeCompare(b.name) || b.at - a.at,
};

export function arrange(list: RunEntry[], wanted: Wanted): RunEntry[] {
  const { query, collection, environment, verdict, source, order } = wanted;
  const words = fold(query.trim());
  return list
    .filter(
      (entry) =>
        (!words || fold(`${entry.name} ${entry.environmentName}`).includes(words)) &&
        (!collection || isAbout(entry, collection)) &&
        (!environment || entry.environmentName === environment) &&
        (verdict === 'all' || verdictOf(entry) === verdict) &&
        (!source || entry.source === source),
    )
    .toSorted(ORDERS[order]);
}
