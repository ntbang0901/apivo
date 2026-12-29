import type { HistoryEntry } from '@/engine/api';
import { isUnnamed } from '@/state/blank';
import { dayAround, dayTitle } from '../parts/days';

/** One row of the list: a day heading, or one send. */
export type Row =
  { key: string; title: string; entry: null } | { key: string; title: null; entry: HistoryEntry };

export const DAY_HEIGHT = 28;
export const ENTRY_HEIGHT = 44;
export const heightOf = (row: Row | undefined): number => (row?.entry ? ENTRY_HEIGHT : DAY_HEIGHT);
export const keyOf = (id: number): string => `send-${id}`;

/** Groups sends by day. Order is kept as received, newest on top. */
export function rowsOf(entries: HistoryEntry[], now: number): Row[] {
  const rows: Row[] = [];
  let from = Number.POSITIVE_INFINITY;
  let to = Number.NEGATIVE_INFINITY;
  const days = new Set<number>();
  for (const entry of entries) {
    if (entry.at < from || entry.at >= to) {
      [from, to] = dayAround(entry.at);
      // Keyed by day so the row stays put when new sends arrive. With the clock turned back a day can appear
      // twice.
      const key = days.has(from) ? `day-${from}-${entry.id}` : `day-${from}`;
      days.add(from);
      rows.push({ key, title: dayTitle(entry.at, now), entry: null });
    }
    rows.push({ key: keyOf(entry.id), title: null, entry });
  }
  return rows;
}

/** Longer than this no row shows it all, and WebKit leaves the whole line blank. */
const LONGEST = 300;

/** The address for skimming: drops `https://` and shows accented text instead of `%C3%A1`. */
export function shownAddress(url: string): string {
  const text = url.replace(/^https?:\/\//i, '');
  try {
    return decodeURI(text).slice(0, LONGEST);
  } catch {
    return text.slice(0, LONGEST);
  }
}

/**
 * Splits the address right before the last path segment. Short of room, the head is cut first, since sends
 * often share a server and differ only at the end.
 */
export function splitAddress(address: string): [head: string, tail: string] {
  const path = address.search(/[?#]/);
  const end = path < 0 ? address.length : path;
  const slash = address.lastIndexOf('/', end - 2);
  return slash <= 0 ? [address, ''] : [address.slice(0, slash), address.slice(slash)];
}

/** The request's name, or an empty string when the user never named it. */
export function nameOfEntry({ name }: HistoryEntry): string {
  return isUnnamed(name) ? '' : name;
}
