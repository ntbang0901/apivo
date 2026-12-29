import type { GrpcDefinitionView, GrpcMethod } from '@/engine/api';
import { CLEAR, score, wordsOf } from '@/search/match';

export type Row = { service: string; comment: string } | { method: GrpcMethod; index: number };

interface Rows {
  rows: Row[];
  methods: GrpcMethod[];
  /** The method to preselect: the best match while searching, otherwise the request's method. */
  best: number;
}

/** Matching methods, keeping the file's service order. With a clear match, scattered ones are dropped. */
export function rowsOf(view: GrpcDefinitionView | null, query: string, chosen: string): Rows {
  const words = wordsOf(query).length;
  const rated = (view?.services ?? []).map((service) => ({
    service,
    found: service.methods
      .map((method) => ({
        method,
        points: words ? score(query, method.path, method.comment) : CLEAR,
      }))
      .filter(({ points }) => points > 0),
  }));
  const isClear = ({ points }: { points: number }) => points >= CLEAR * words;
  const anyClear = rated.some(({ found }) => found.some(isClear));
  const rows: Row[] = [];
  const methods: GrpcMethod[] = [];
  let best = 0;
  let most = 0;
  for (const { service, found } of rated) {
    const kept = anyClear ? found.filter(isClear) : found;
    if (kept.length) rows.push({ service: service.name, comment: service.comment });
    for (const { method, points } of kept) {
      const index = methods.push(method) - 1;
      rows.push({ method, index });
      const fit = words ? points : Number(method.path === chosen);
      if (fit > most) [best, most] = [index, fit];
    }
  }
  return { rows, methods, best };
}
