import { create } from 'zustand';
import type { HistoryEntry, HistoryFilter } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { equal } from '@/state/equal';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** One list of sends being viewed: the whole workspace's, or one request's. */
export interface Feed {
  filter: HistoryFilter;
  /** Newest first. */
  entries: HistoryEntry[];
  /** There are older rows not loaded. */
  more: boolean;
  busy: boolean;
  /** Read at least once with this filter. */
  ready: boolean;
  problem: string | null;
}

export const PAGE = 200;
/** The whole workspace's list. A request's list is keyed by the request ID. */
export const EVERYTHING = '';

/** Running a collection sends dozens of messages a second; rereading each time is too much. */
const REFRESH_DELAY = 120;

export const useFeeds = create<Record<string, Feed>>(() => ({}));
export const feedOf = (key: string): Feed | undefined => useFeeds.getState()[key];

const runs = new Map<string, number>();
const timers = new Map<string, ReturnType<typeof setTimeout>>();

function put(key: string, change: Partial<Feed>): void {
  useFeeds.setState((feeds) => (feeds[key] ? { [key]: { ...feeds[key], ...change } } : {}));
}

async function read(key: string, page: { limit: number; before?: number }): Promise<void> {
  const feed = feedOf(key);
  if (!feed) return;
  const run = (runs.get(key) ?? 0) + 1;
  runs.set(key, run);
  const isLatest = () => runs.get(key) === run && feedOf(key) !== undefined;
  put(key, { busy: true });
  try {
    const found = await call('history.list', { ...feed.filter, ...page });
    if (!isLatest()) return;
    put(key, {
      entries: page.before ? [...(feedOf(key)?.entries ?? []), ...found] : found,
      more: found.length === page.limit,
      busy: false,
      ready: true,
      problem: null,
    });
  } catch (error) {
    if (isLatest()) put(key, { busy: false, problem: errorMessage(error) });
  }
}

/** Reads the list if absent. Changing the filter keeps the old content until the new arrives. */
export async function openFeed(key: string, filter: HistoryFilter): Promise<void> {
  const known = feedOf(key);
  if (known && equal(known.filter, filter) && (known.ready || known.busy)) return;
  const blank = { entries: [], more: false, ready: false };
  useFeeds.setState({ [key]: { ...blank, ...known, filter, busy: true, problem: null } });
  await read(key, { limit: PAGE });
}

export function closeFeed(key: string): void {
  const { [key]: closed, ...feeds } = useFeeds.getState();
  if (closed) useFeeds.setState(feeds, true);
}

export async function readMore(key: string): Promise<void> {
  const feed = feedOf(key);
  const last = feed?.entries.at(-1);
  if (!feed?.more || feed.busy || !last) return;
  await read(key, { limit: PAGE, before: last.id });
}

/** Rereads exactly as many rows as held, so someone deep down is not pulled to the top. */
export function refreshFeed(key: string): Promise<void> {
  const count = feedOf(key)?.entries.length ?? 0;
  return read(key, { limit: Math.max(PAGE, count) });
}

/** Drops deleted rows at once without waiting for a reread. */
export function dropEntries(ids: number[]): void {
  const gone = new Set(ids);
  for (const [key, { entries }] of Object.entries(useFeeds.getState())) {
    put(key, { entries: entries.filter(({ id }) => !gone.has(id)) });
  }
}

function refreshSoon(key: string): void {
  if (timers.has(key)) return;
  const timer = setTimeout(() => {
    timers.delete(key);
    void refreshFeed(key);
  }, REFRESH_DELAY);
  timers.set(key, timer);
}

const refreshAll = () => Object.keys(useFeeds.getState()).forEach(refreshSoon);
onEngine('historyChanged', refreshAll);
onEngine('resync', refreshAll);
onEngine('historyAdded', ({ entry }) => {
  for (const [key, { filter, entries, busy }] of Object.entries(useFeeds.getState())) {
    const { item, ...rest } = filter;
    if (item && item !== entry.item) continue;
    // Only the engine knows whether a row matches the filter, and a read in flight may not see it.
    if (busy || Object.keys(rest).length) refreshSoon(key);
    else if (!entries.some(({ id }) => id === entry.id)) put(key, { entries: [entry, ...entries] });
  }
});
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  for (const timer of timers.values()) clearTimeout(timer);
  timers.clear();
  useFeeds.setState({}, true);
});
