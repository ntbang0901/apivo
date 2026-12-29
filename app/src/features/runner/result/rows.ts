import type { RowOutcome, RunComparison, RunItemInfo, RunRow } from '@/engine/api';
import { fold } from '@/search/match';
import { namedOr } from '@/ui/ItemName';

export type Filter = 'all' | RowOutcome | 'warned' | 'broken' | 'fixed';

export interface View {
  filter: Filter;
  query: string;
  comparison: RunComparison | null;
}

/** With more iterations than this they fold, opening only the first failed one. */
export const OPEN_LAPS = 5;

export type Line =
  | {
      type: 'lap';
      key: string;
      iteration: number;
      open: boolean;
      count: number;
      /** The number of rows not passing, among the filtered ones. */
      bad: number;
    }
  | { type: 'folder'; key: string; name: string }
  | { type: 'row'; key: string; row: RunRow; inside: boolean };

const isBad = ({ outcome }: RunRow) => outcome === 'failed' || outcome === 'error';

/** Checks row by row. Returns `null` when all pass, to avoid walking tens of thousands of rows. */
function picker(items: RunItemInfo[], { filter, query, comparison }: View) {
  const words = fold(query.trim());
  if (filter === 'all' && !words) return null;
  const changed =
    filter === 'broken' || filter === 'fixed' ? new Set(comparison?.[filter]) : undefined;
  const named = words
    ? new Set(
        items.flatMap(({ name, method, path }, index) =>
          fold(`${method} ${path.slice(1).join(' ')} ${name}`).includes(words) ? index : [],
        ),
      )
    : undefined;
  return (row: RunRow) =>
    (changed
      ? changed.has(row.seq)
      : filter === 'all' || (filter === 'warned' ? row.warnings > 0 : row.outcome === filter)) &&
    (named?.has(row.item) ?? true);
}

interface Lap {
  rows: RunRow[];
  bad: number;
}

/** The filtered rows grouped by iteration. Iterations run together, so their rows arrive interleaved. */
export function lapsOf(rows: RunRow[], items: RunItemInfo[], view: View): Map<number, Lap> {
  const picks = picker(items, view);
  const laps = new Map<number, Lap>();
  for (const row of rows) {
    // A gap is a row not yet arrived.
    if (!row || (picks && !picks(row))) continue;
    let lap = laps.get(row.iteration);
    if (!lap) {
      lap = { rows: [], bad: 0 };
      laps.set(row.iteration, lap);
    }
    lap.rows.push(row);
    if (isBad(row)) lap.bad += 1;
  }
  return new Map([...laps].sort(([a], [b]) => a - b));
}

/** Which iterations are open before the user folds or opens any. */
export function openByDefault(laps: Map<number, Lap>): (iteration: number) => boolean {
  if (laps.size <= OPEN_LAPS) return () => true;
  const [first] = [...laps].find(([, { bad }]) => bad > 0) ?? [...laps.keys()].map((lap) => [lap]);
  return (iteration) => iteration === first;
}

/** `hasLaps` means the run has more than one iteration, even if the filter leaves only one. */
export function linesOf(
  laps: Map<number, Lap>,
  items: RunItemInfo[],
  hasLaps: boolean,
  isOpen: (iteration: number) => boolean,
): Line[] {
  // Running one collection, its name is already at the top of the tab.
  const hasRoots = new Set(items.map(({ path }) => path[0])).size > 1;
  const places = items.map(({ path }) =>
    path
      .slice(hasRoots ? 0 : 1)
      .map(namedOr)
      .join(' / '),
  );
  const lines: Line[] = [];
  for (const [iteration, { rows, bad }] of laps) {
    const open = !hasLaps || isOpen(iteration);
    if (hasLaps) {
      lines.push({
        type: 'lap',
        key: `lap ${iteration}`,
        iteration,
        open,
        count: rows.length,
        bad,
      });
    }
    if (!open) continue;
    let place = '';
    for (const row of rows) {
      const own = places[row.item] ?? '';
      if (own !== place) {
        place = own;
        if (own) lines.push({ type: 'folder', key: `folder ${row.seq}`, name: own });
      }
      lines.push({ type: 'row', key: `row ${row.seq}`, row, inside: place !== '' });
    }
  }
  return lines;
}

/** The next failed row after `from`, wrapping around. Looks inside folded iterations too. */
export function nextBad(laps: Map<number, Lap>, from: number | null, step: 1 | -1): RunRow | null {
  const all = [...laps.values()].flatMap(({ rows }) => rows);
  const at = all.findIndex(({ seq }) => seq === from);
  const start = at < 0 && step < 0 ? all.length : at;
  for (let far = 1; far <= all.length; far += 1) {
    const row = all.at((start + far * step) % all.length);
    if (row && isBad(row)) return row;
  }
  return null;
}
