import type { RowOutcome, RunComparison, RunItemInfo, RunRow } from '@/engine/api';
import { fold } from '@/search/match';
import { namedOr } from '@/ui/ItemName';

export type Filter = 'all' | RowOutcome | 'warned' | 'broken' | 'fixed';

export interface View {
  filter: Filter;
  query: string;
  comparison: RunComparison | null;
}

/** Nhiều vòng hơn thế này thì các vòng gập lại, chỉ mở vòng hỏng đầu tiên. */
export const OPEN_LAPS = 5;

export type Line =
  | {
      type: 'lap';
      key: string;
      iteration: number;
      open: boolean;
      count: number;
      /** Số dòng không đạt, trong những dòng đang được lọc. */
      bad: number;
    }
  | { type: 'folder'; key: string; name: string }
  | { type: 'row'; key: string; row: RunRow; inside: boolean };

const isBad = ({ outcome }: RunRow) => outcome === 'failed' || outcome === 'error';

/** Kiểm tra từng dòng. Trả về `null` khi dòng nào cũng qua, để khỏi đi hết mấy vạn dòng. */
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

/** Các dòng qua bộ lọc, gom theo vòng. Nhiều vòng chạy cùng lúc thì dòng của chúng tới xen nhau. */
export function lapsOf(rows: RunRow[], items: RunItemInfo[], view: View): Map<number, Lap> {
  const picks = picker(items, view);
  const laps = new Map<number, Lap>();
  for (const row of rows) {
    // Chỗ trống là dòng chưa tới.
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

/** Vòng nào đang mở khi người dùng chưa tự gập hay mở. */
export function openByDefault(laps: Map<number, Lap>): (iteration: number) => boolean {
  if (laps.size <= OPEN_LAPS) return () => true;
  const [first] = [...laps].find(([, { bad }]) => bad > 0) ?? [...laps.keys()].map((lap) => [lap]);
  return (iteration) => iteration === first;
}

/** `hasLaps` là lần chạy có hơn một vòng, dù bộ lọc có thể chỉ còn một. */
export function linesOf(
  laps: Map<number, Lap>,
  items: RunItemInfo[],
  hasLaps: boolean,
  isOpen: (iteration: number) => boolean,
): Line[] {
  // Chạy một collection thì tên nó đã nằm ở đầu tab.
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

/** Dòng hỏng kế tiếp sau `from`, hết thì quay lại từ đầu. Tìm cả trong những vòng đang gập. */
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
