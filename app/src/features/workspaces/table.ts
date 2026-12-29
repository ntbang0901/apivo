import type { KnownWorkspace, WorkspaceDetails } from '@/engine/api';
import { score } from '@/search/match';

export type Column = 'name' | 'path' | 'branch' | 'openedAt' | 'size';
export type Shown = 'all' | 'git' | 'archived';

export interface TableView {
  shown: Shown;
  by: Column;
  /** Largest first, newest first. */
  down: boolean;
}

type Details = Record<string, WorkspaceDetails | null>;

const BELONGS: Record<Shown, (known: KnownWorkspace) => boolean> = {
  all: ({ archivedAt }) => archivedAt === null,
  git: ({ archivedAt, branch }) => archivedAt === null && branch !== null,
  archived: ({ archivedAt }) => archivedAt !== null,
};

export const pick = (list: KnownWorkspace[], shown: Shown): KnownWorkspace[] =>
  list.filter(BELONGS[shown]);

const words = new Intl.Collator('vi', { numeric: true, sensitivity: 'base' });

/** Rows matching the search, sorted by column. Rows with unknown values are always last. */
export function arrange(
  list: KnownWorkspace[],
  { shown, by, down }: TableView,
  query: string,
  details: Details,
): KnownWorkspace[] {
  const value = (known: KnownWorkspace) =>
    by === 'size' ? (details[known.id]?.size ?? null) : known[by];
  const compare = (a: string | number, b: string | number) =>
    typeof a === 'number' && typeof b === 'number' ? a - b : words.compare(String(a), String(b));
  return pick(list, shown)
    .filter(({ name, path }) => !query.trim() || score(query, name, path) > 0)
    .toSorted((one, two) => {
      const [a, b] = [value(one), value(two)];
      if (a === null || b === null) return Number(a === null) - Number(b === null);
      return down ? compare(b, a) : compare(a, b);
    });
}
